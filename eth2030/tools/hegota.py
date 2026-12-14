"""Loopback EL pair and Heze parent-request transition with public EF proof data."""

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import tomllib
from contextlib import ExitStack, contextmanager
from pathlib import Path

import rlp
from eth_keys import keys
from eth_utils import keccak

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / (
    "tooling/ef_tests/engine/vectors/eest/for_bogota/bogota/"
    "eip8483_pq_material_registration/pq_registrations/registrations.json"
)
DIGEST = "33084dc433b24874db627d266dcb0523a688018b498f08d50a374a8c0afb5254"
ZERO = "0x" + "00" * 32
FORK_SLOT = 8
SLOT_SECONDS = 6


def build_probe(checkout, root):
    """Build against Lighthouse's own Orbit crates without modifying either checkout."""
    pinned = "abbdc5e9cfad9db9b03d312fe24d1958dca5005b"
    inputs = ["Cargo.toml", "Cargo.lock", "consensus/orbit", "crypto/orbit"]
    subprocess.run(
        ["git", "diff", "--exit-code", "--quiet", pinned, "--", *inputs],
        cwd=checkout,
        check=True,
    )
    project = root / "probe"
    project.mkdir()
    source = Path(__file__).with_name("hegota_orbit.rs")
    manifest = f"""
[package]
name = "orbit-pair"
version = "0.1.0"
edition = "2024"
publish = false

[[bin]]
name = "orbit-pair"
path = {json.dumps(str(source.resolve()))}

[dependencies]
orbit_crypto = {{ path = {json.dumps(str(checkout / "crypto/orbit"))} }}
orbit_consensus = {{ path = {json.dumps(str(checkout / "consensus/orbit"))} }}
ethereum_ssz = "0.10.0"
tree_hash = "0.12.0"
getrandom = "0.3"
zeroize = "1"

[patch.crates-io]
"""
    patches = tomllib.loads((checkout / "Cargo.toml").read_text())["patch"]["crates-io"]
    for name in (
        "ethereum_ssz",
        "ethereum_ssz_derive",
        "ssz_types",
        "tree_hash",
        "tree_hash_derive",
    ):
        patch = patches[name]
        manifest += f'{name} = {{ git = "{patch["git"]}", rev = "{patch["rev"]}" }}\n'
    (project / "Cargo.toml").write_text(manifest)
    (project / "Cargo.lock").write_bytes((checkout / "Cargo.lock").read_bytes())
    target = root.parent / "ethrex-orbit-probe-target"
    subprocess.run(
        ["cargo", "build", "--quiet", "--target-dir", target], cwd=project, check=True
    )
    # Keep this run independent of any rebuild targeting the shared Cargo cache.
    binary = root / "orbit-pair"
    shutil.copy2(target / "debug/orbit-pair", binary)
    return binary


def unhex(value):
    return bytes.fromhex(value.removeprefix("0x"))


def hex0(data):
    return "0x" + bytes(data).hex()


def proof_calls():
    raw = FIXTURE.read_bytes()
    if hashlib.sha256(raw).hexdigest() != DIGEST:
        raise ValueError("expected the pinned Bogota devnet-0 registration fixture")
    cases = json.loads(raw)
    calls = []
    for kind, index, size in [("validator", 0, 2014), ("builder", 1, 1978)]:
        (case,) = [
            v
            for k, v in cases.items()
            if k.endswith(f"-{kind}-multiple_from_same_eoa]")
        ]
        tx = case["engineNewPayloads"][0]["params"][0]["transactions"][index]
        fields = rlp.decode(unhex(tx))
        assert len(fields[5]) == size
        calls.append((fields[3], fields[5]))
    return calls


def transaction(wallet, nonce, to, data):
    # Proof messages bind the EF chain ID. Use a fresh local sender for each run.
    fields = [nonce, 2_000_000_000, 3_000_000, to, 500_000_000_000_000, data]
    sig = wallet.sign_msg_hash(keccak(rlp.encode(fields + [1, 0, 0])))
    return rlp.encode(fields + [37 + sig.v, sig.r, sig.s])


@contextmanager
def node(root, name, binary):
    from p3_beacon_devnet import port, rpc, wait

    directory = root / name
    directory.mkdir()
    key = os.urandom(32)
    jwt = directory / "jwt.hex"
    jwt.write_text(key.hex())
    public, auth = port(), port()
    command = [
        binary,
        "--network",
        root / "genesis.json",
        "--p2p.disabled",
        "--datadir",
        directory / "data",
        "--syncmode",
        "full",
        "--http.addr",
        "127.0.0.1",
        "--http.port",
        public,
        "--authrpc.addr",
        "127.0.0.1",
        "--authrpc.port",
        auth,
        "--authrpc.jwtsecret",
        jwt,
    ]

    def call(method, params):
        engine = method.startswith("engine_")
        return rpc(
            f"http://127.0.0.1:{auth if engine else public}",
            method,
            params,
            key if engine else None,
        )

    with (directory / "node.log").open("wb") as log:
        process = subprocess.Popen(
            list(map(str, command)), cwd=directory, stdout=log, stderr=subprocess.STDOUT
        )
        try:

            def ready():
                if process.poll() is not None:
                    raise RuntimeError(f"{name} stopped during startup")
                return call("engine_exchangeCapabilities", [[]])

            methods = wait(name, ready)
            assert {
                "engine_forkchoiceUpdatedV4",
                "engine_getPayloadV6",
                "engine_newPayloadV5",
            } <= set(methods)
            assert "engine_getOrbitManifestV1" not in methods
            yield call
        finally:
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=20)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()


def request_hash(items):
    digests = b"".join(hashlib.sha256(item).digest() for item in items)
    return hex0(hashlib.sha256(digests).digest())


def snapshot(path, name, value):
    (path / f"{name}.ssz").write_bytes(value.encode_bytes())
    (path / f"{name}.root").write_bytes(value.hash_tree_root())


class Consensus:
    """Drive the pinned parent-payload functions and compare with native Orbit."""

    def __init__(self, root, probe, sender, calls, start):
        from d01_reference_fixtures import spec_copy
        from eth_consensus_specs.test.helpers.genesis import create_genesis_state

        self.root, self.probe = root, probe
        common = {
            "GLOAS_FORK_EPOCH": 0,
            "HEZE_FORK_EPOCH": 1,
            "HEZE_FORK_VERSION": bytes.fromhex("85580000"),
        }
        self.heze = spec_copy("minimal", "heze", **common)
        self.pq = spec_copy(
            "minimal",
            CORE_SIZE=12,
            ORBIT_SIZE=4,
            PQ_FORK_EPOCH=2,
            PQ_FORK_VERSION=bytes.fromhex("85580001"),
            **common,
        )
        g = self.heze.gloas
        pre = create_genesis_state(
            g,
            [g.MIN_ACTIVATION_BALANCE] * 32,
            g.MIN_ACTIVATION_BALANCE,
            builder_count=2,
        )
        pre.genesis_time = start
        pre.validators[0].pubkey = calls[0][1][:48]
        pre.builders[0].pubkey = calls[1][1][:48]
        pre.builders[0].execution_address = sender
        for validator in pre.validators:
            validator.withdrawal_credentials = bytes([1]) + bytes(11) + sender
        pre.genesis_validators_root = pre.validators.hash_tree_root()
        (root / "genesis.root").write_bytes(pre.genesis_validators_root)
        (root / "validators.bin").write_bytes(
            b"".join(bytes(pre.validators[i].pubkey) for i in range(1, 25))
        )
        subprocess.run([probe, "generate"], cwd=root, check=True)
        self.extra = [
            (calls[0][0], (root / f"call-{i}.bin").read_bytes()) for i in range(24)
        ]
        g.process_slots(pre, g.Slot(FORK_SLOT))
        self.state = self.heze.upgrade_to_heze(pre)
        self.roots = []

    def consume(self, slot, head, items):
        h, state = self.heze, self.state
        child = slot + 1
        if state.slot != child:
            h.process_slots(state, h.Slot(child))
        requests = h.get_execution_requests(items)
        assert list(h.get_execution_requests_list(requests)) == items
        # A pre-fork parent's bid still commits to the five-list Gloas container.
        root = h.hash_tree_root(
            h.gloas.ExecutionRequests() if slot < FORK_SLOT else requests
        )
        state.latest_block_header.slot = slot
        state.latest_execution_payload_bid = h.ExecutionPayloadBid(
            slot=slot, block_hash=h.Hash32(unhex(head)), execution_requests_root=root
        )
        block = h.BeaconBlock(slot=child)
        block.body.signed_execution_payload_bid.message.parent_block_hash = unhex(head)
        block.body.parent_execution_requests = requests

        # Do not pre-populate registrations. Compute the parent settlement without
        # requests so the native helper starts from the same non-registration fields.
        before = state.copy()
        h.apply_parent_execution_payload(before, h.ExecutionRequests())
        if slot == FORK_SLOT:
            for malformed in (
                [b"\x07" + bytes(104)],
                items[::-1],
                [items[0], items[0]],
            ):
                try:
                    h.get_execution_requests(malformed)
                except AssertionError:
                    pass
                else:
                    raise AssertionError("invalid Heze request sequence accepted")
        if items:
            altered = state.copy()
            altered.latest_execution_payload_bid.execution_requests_root = bytes(32)
            try:
                h.process_parent_execution_payload(altered, block)
            except AssertionError:
                pass
            else:
                raise AssertionError("wrong parent commitment accepted")
        h.process_parent_execution_payload(state, block)
        assert bytes(state.latest_block_hash) == unhex(head)
        path = self.root / f"parent-{slot}"
        path.mkdir()
        payloads = {item[0]: item[1:] for item in items}
        for tag in (5, 6):
            (path / f"{tag:02x}.bin").write_bytes(payloads.get(tag, b""))
        snapshot(path, "before", before)
        snapshot(path, "requests", requests)
        snapshot(path, "after", state)
        subprocess.run([self.probe, "process"], cwd=path, check=True)
        self.roots.append(
            {
                "parent": slot,
                "child": child,
                "bid": hex0(root),
                "state": hex0(state.hash_tree_root()),
                "validators": len(state.validator_pq_registrations),
                "builders": len(state.builder_pq_registrations),
            }
        )

    def upgrade(self):
        h, state, pq = self.heze, self.state, self.pq
        assert len(state.validator_pq_registrations) == 25
        assert len(state.builder_pq_registrations) == 1
        assert {
            int(r.validator_index) for r in state.validator_pq_registrations
        } == set(range(25))
        h.process_slots(state, h.Slot(16))
        snapshot(self.root, "pre", state)
        post = pq.upgrade_to_pq(state.copy())
        snapshot(self.root, "post", post)
        subprocess.run([self.probe, "upgrade"], cwd=self.root, check=True)
        for record in state.validator_pq_registrations:
            v = post.validators[record.validator_index]
            assert bytes(v.pubkey) + bytes(v.vrf_root) == bytes(record.pq_data)
            assert v.exit_epoch == pq.FAR_FUTURE_EPOCH
        assert all(post.validators[i].exit_epoch == 2 for i in range(25, 32))
        assert post.builders[0].pubkey == state.builder_pq_registrations[0].pq_data
        sets = []
        for epoch in (2, 3):
            committee = pq.get_attesting_set(post, pq.Epoch(epoch))
            core, orbit = (
                list(map(int, committee.core)),
                list(map(int, committee.orbit)),
            )
            assert len(core) == 12 and len(orbit) == 4 and set(core).isdisjoint(orbit)
            assert set(core + orbit) <= set(range(25))
            sets.append({"epoch": epoch, "core": core, "orbit": orbit})
        assert sets[0]["core"] == sets[1]["core"]
        summary = {
            "parents": self.roots,
            "upgrade": hex0(post.hash_tree_root()),
            "sets": sets,
        }
        (self.root / "consensus.json").write_text(json.dumps(summary, indent=2))
        print("Heze and Orbit SSZ matched", summary["upgrade"], sets)


def execute(root, binary, probe):
    wallet = keys.PrivateKey(os.urandom(32))
    sender = wallet.public_key.to_canonical_address()
    calls = proof_calls()
    genesis = json.loads((ROOT / "fixtures/genesis/l1-hegota.json").read_bytes())
    start = int(time.time()) - 120
    genesis["timestamp"] = hex(start)
    genesis["config"].update(chainId=1, hegotaTime=start + SLOT_SECONDS * FORK_SLOT)
    genesis["alloc"][hex0(sender)] = {"balance": hex(10**20)}
    (root / "genesis.json").write_text(json.dumps(genesis))
    consensus = Consensus(root, probe, sender, calls, start)
    trace = []
    with ExitStack() as stack:
        producer, verifier = [
            stack.enter_context(node(root, n, binary)) for n in ("producer", "verifier")
        ]
        head = producer("eth_getBlockByNumber", ["latest", False])["hash"]
        consensus.state.latest_block_hash = unhex(head)
        choice = {
            "headBlockHash": head,
            "safeBlockHash": head,
            "finalizedBlockHash": head,
        }
        fcu = "engine_forkchoiceUpdatedV4"
        for client in (producer, verifier):
            assert client("eth_getBlockByNumber", ["latest", False])["hash"] == head
            assert client(fcu, [choice, None])["payloadStatus"]["status"] == "VALID"
        nonce = 0
        for slot in range(7, 15):
            expected = []
            batch = []
            if slot == FORK_SLOT:
                # Submit builder first. System calls still emit validator then builder.
                batch = list(reversed(calls))
                expected = [
                    bytes([tag]) + sender + data[:-1894]
                    for tag, (_, data) in enumerate(calls, 5)
                ]
            elif 9 <= slot <= 12:
                offset = (slot - 9) * 6
                batch = consensus.extra[offset : offset + 6]
                expected = [
                    bytes([5]) + b"".join(sender + data[:-1894] for _, data in batch)
                ]
            elif slot == 13:
                to, data = calls[0]
                batch = [(to, data[:-1] + bytes([data[-1] ^ 1]))]
            hashes = []
            for to, data in batch:
                raw = transaction(wallet, nonce, to, data)
                txid = producer("eth_sendRawTransaction", [hex0(raw)])
                assert txid == hex0(keccak(raw))
                hashes.append(txid)
                nonce += 1
            attrs = {
                "timestamp": hex(start + SLOT_SECONDS * slot),
                "prevRandao": ZERO,
                "suggestedFeeRecipient": hex0(bytes(20)),
                "withdrawals": [],
                "parentBeaconBlockRoot": ZERO,
                "slotNumber": hex(slot),
                "targetGasLimit": genesis["gasLimit"],
                "inclusionListTransactions": [],
            }
            job = producer(fcu, [choice, attrs])
            assert job["payloadStatus"]["status"] == "VALID", job
            time.sleep(0.4)
            result = producer("engine_getPayloadV6", [job["payloadId"]])
            payload = result["executionPayload"]
            requests = list(map(unhex, result["executionRequests"]))
            assert payload["parentHash"] == choice["headBlockHash"]
            assert int(payload["timestamp"], 16) == start + SLOT_SECONDS * slot
            assert [hex0(keccak(unhex(tx))) for tx in payload["transactions"]] == hashes
            assert requests == expected, (slot, list(map(len, requests)))
            head = payload["blockHash"]
            choice["headBlockHash"] = head
            for client in (verifier, producer):
                status = client(
                    "engine_newPayloadV5",
                    [payload, [], ZERO, result["executionRequests"]],
                )
                assert (
                    status["status"] == "VALID" and status["latestValidHash"] == head
                ), status
                assert client(fcu, [choice, None])["payloadStatus"]["status"] == "VALID"
                block = client("eth_getBlockByNumber", ["latest", False])
                assert block["hash"] == head and block["requestsHash"] == request_hash(
                    requests
                )
                for txid in hashes:
                    receipt = client("eth_getTransactionReceipt", [txid])
                    assert int(receipt["status"], 16) == int(slot != 13), receipt[
                        "status"
                    ]
            consensus.consume(slot, head, requests)
            trace.append(
                {
                    "slot": slot,
                    "block": head,
                    "requests": result["executionRequests"],
                    "commitment": request_hash(requests),
                    "transactions": hashes,
                }
            )
            print("Verified slot", slot, "request lengths", list(map(len, requests)))
            (root / "trace.json").write_text(json.dumps(trace, indent=2))
    consensus.upgrade()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--spec", type=Path, required=True)
    parser.add_argument("--lighthouse", type=Path, required=True)
    parser.add_argument(
        "--lab", type=Path, default=ROOT.parent / "eth2030-orbit-default/tools/orbit"
    )
    parser.add_argument(
        "--bin", type=Path, default=ROOT / "eth2030/target/debug/ethrex"
    )
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions must be enabled")
    from eth_consensus_specs.heze import minimal as heze
    from eth_consensus_specs.pq import minimal as pq

    for module in (heze, pq):
        if not Path(module.__file__).resolve().is_relative_to(args.spec.resolve()):
            parser.error(
                "use the generated modules from the selected consensus checkout"
            )
    sys.path.insert(0, str(args.lab.resolve()))
    from d01_reference_fixtures import validate_checkout

    if (
        validate_checkout(args.spec.resolve())
        != "fcf6be6872e91266d3b3d73228f8ffb652668c17"
    ):
        parser.error("wrong consensus revision")
    os.umask(0o077)
    cache = Path.home() / ".cache/eth2030"
    cache.mkdir(parents=True, exist_ok=True)
    root = Path(tempfile.mkdtemp(dir=cache, prefix="ethrex-hegota-"))
    print(root)
    probe = build_probe(args.lighthouse.resolve(), root)
    execute(root, args.bin.resolve(), probe)


if __name__ == "__main__":
    main()
