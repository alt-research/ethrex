"""Fresh, loopback-only D04 chain. Keep the run directory and all signing history."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
PROJECTS = ROOT.parent.parent
REVISION = "fcf6be6872e91266d3b3d73228f8ffb652668c17"


def execution_head(read_head, slot, contiguous, timeout=4):
    """The BN can publish its slot before forkchoice reaches the EL."""
    deadline = time.monotonic() + timeout
    while True:
        head = read_head()
        height = int(head["number"], 16)
        if not contiguous or height == slot:
            return head
        if height > slot or time.monotonic() >= deadline:
            raise RuntimeError(f"expected execution height {slot}, observed {height}")
        time.sleep(0.1)


def run(args, root):
    sys.path.insert(0, str(args.lab))
    from d01_reference_fixtures import spec_copy, validate_checkout
    from d04_contract_lab import custody_genesis
    from native_vc_lab import PublicKeys
    from p3_beacon_devnet import http, js, port, rpc, wait
    from p3_reference_fixtures import prepare
    from eth_consensus_specs.test.helpers.gloas.state import initialize_ptc_window

    if validate_checkout(args.spec) != REVISION:
        raise ValueError("expected D04 consensus revision")
    processes = []
    if args.lifecycle:
        from lifecycle import Lifecycle
        lifecycle = Lifecycle(root, args.lighthouse)

    def launch(name, command, once=False):
        with (root / (name + ".log")).open("ab") as log:
            p = subprocess.Popen(list(map(str, command)), cwd=root,
                                 stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
        processes.append((name, p))
        if once and p.wait(timeout=180) != 0:
            raise RuntimeError(f"{name} exited, see {root}/{name}.log")
        return p

    def alive():
        for name, p in processes:
            if p.poll() is not None:
                raise RuntimeError(f"{name} exited, see {root}/{name}.log")

    def call(name, command):
        launch(name, command, once=True)
        processes.pop()

    try:
        public = []
        for name, count in [("validators", 32), ("builders", 2)]:
            directory = root / name
            call(name, [args.lighthouse, "orbit-validator", "generate", "--directory", directory,
                        "--count", count, "--last-leaf", 255, "--vrf-last-slot", 255])
            public.extend(json.loads((directory / "public.json").read_text()))
        common = dict(HEZE_FORK_EPOCH=0, HEZE_FORK_VERSION=bytes.fromhex("85580000"), GLOAS_FORK_EPOCH=0)
        s = spec_copy("minimal", CORE_SIZE=12, ORBIT_SIZE=4, PQ_FORK_EPOCH=0,
                      PQ_FORK_VERSION=bytes.fromhex("85580001"), **common)
        h = spec_copy("minimal", "heze", **common)
        pre, _, _ = prepare(h, "ethrex-d04", 32, PublicKeys(public))
        genesis_time = int(time.time()) + 18
        pre.genesis_time = genesis_time
        pre.fork.previous_version = h.Version(bytes.fromhex("85580000"))
        pre.fork.current_version = pre.fork.previous_version
        pre.fork.epoch = 0
        pre.latest_execution_payload_bid = h.ExecutionPayloadBid(
            block_hash=h.Hash32(bytes([17])*32), execution_requests_root=h.hash_tree_root(h.ExecutionRequests()))
        pre.latest_block_hash = pre.latest_execution_payload_bid.block_hash
        state = s.upgrade_to_pq(pre.copy())
        custody_genesis(s, state, lifecycle.address if args.lifecycle else bytes([18])*20, full_cohort=True)
        state.genesis_validators_root = state.validators.hash_tree_root()
        out = root / "execution"
        call("genesis", [args.bin / "orbit-genesis", "--output", out, "--genesis-time", genesis_time,
                         "--genesis-validators-root", "0x"+bytes(state.genesis_validators_root).hex()] + (["--fund", "0x"+lifecycle.address.hex()] if args.lifecycle else []))
        manifest = out / "orbit.json"
        m = json.loads(manifest.read_text())
        state.fork.previous_version = state.fork.current_version
        state.latest_block_header = s.BeaconBlockHeader(body_root=s.hash_tree_root(s.BeaconBlockBody()))
        state.latest_block_hash = s.Hash32(bytes.fromhex(m["execution_genesis_hash"][2:]))
        state.latest_execution_payload_bid = s.ExecutionPayloadBid(
            block_hash=state.latest_block_hash, execution_requests_root=s.hash_tree_root(s.ExecutionRequests()))
        state.ptc_window = initialize_ptc_window(s, state)
        anchor = root / "anchor.ssz"
        anchor.write_bytes(bytes([16])+state.encode_bytes())
        header = state.latest_block_header.copy()
        header.state_root = s.hash_tree_root(state)
        net = root / "network"
        net.mkdir()
        (net / "config.yaml").write_bytes((args.spec / "configs/minimal.yaml").read_bytes())
        (net / "deposit_contract_block.txt").write_text("0\n")
        jwt = root / "jwt.hex"
        control = root / "control.hex"
        key = os.urandom(32)
        jwt.write_text(key.hex())
        control.write_text(os.urandom(32).hex())
        pub, auth, rest = port(), port(), port()
        url, engine, cl = [f"http://127.0.0.1:{v}" for v in (pub, auth, rest)]
        el_command = [args.bin / "eth2030-ethrex", "--network", out / "genesis.json",
                      "--orbit-manifest", manifest, "--datadir", root / "el", "--p2p.disabled", "--syncmode", "full",
                      "--http.addr", "127.0.0.1", "--http.port", pub, "--authrpc.addr", "127.0.0.1",
                      "--authrpc.port", auth, "--authrpc.jwtsecret", jwt]
        el = launch("el", el_command)
        def ready():
            alive()
            return rpc(url, "eth_chainId", [])
        assert wait("EL", ready) == hex(31580)
        assert rpc(engine, "engine_getOrbitManifestV1", [], key) == m
        assert "engine_getOrbitManifestV1" in rpc(engine, "engine_exchangeCapabilities", [[]], key)
        for endpoint, secret in [(url, None), (engine, key)]:
            assert rpc(endpoint, "eth_getBlockByNumber", ["0x0", False], secret)["hash"] == m["execution_genesis_hash"]
        print("D04 Engine identity verified")
        binding = dict(manifest=str(manifest), anchor_state=str(anchor), control_token_file=str(control))
        js(root / "bn.json", dict(**binding, anchor_state_root="0x"+bytes(header.state_root).hex(),
            anchor_block_root="0x"+bytes(header.hash_tree_root()).hex(), execution_rpc=url,
            engine_rpc=engine, jwt_secret=str(jwt), experimental_validator_api=True))
        launch("bn", [args.lighthouse, "--testnet-dir", net, "--disable-malloc-tuning",
                      "bn", "--datadir", root / "cl", "--experimental-orbit-config", root / "bn.json",
                      "--http", "--http-port", rest])
        def status():
            alive()
            return http(cl, "/lighthouse/orbit/status")["beacon"]
        wait("beacon", status)
        for name in ("work", "anchors"):
            (root / name).mkdir()
        config = root / "vc.json"
        js(config, dict(**binding, keys=str(root / "validators/keys.json"), work=str(root / "work"),
            retained_anchor=str(root / "anchors"), beacon_nodes=[cl],
            fee_recipient="0x"+"12"*20, dynamic_validators=True))
        call("enroll", [args.lighthouse, "orbit-validator", "enroll", "--config", config])
        launch("vc", [args.lighthouse, "orbit-validator", "run", "--config", config])
        if args.lifecycle:
            lifecycle.start(call, url, cl, s, config)
        restarted = False
        last, deadline = -1, time.monotonic()+60
        trace = []
        while time.monotonic() < deadline:
            current = status()
            slot = int(current["slot"])
            if slot > last:
                last, deadline = slot, time.monotonic()+55
                head = execution_head(
                    lambda: rpc(url, "eth_getBlockByNumber", ["latest", False]),
                    slot, args.contiguous,
                )
                point = dict(slot=slot, finalized=int(current["finalized_epoch"]),
                             height=int(head["number"],16), block=head["hash"])
                if args.lifecycle:
                    lifecycle.observe(point)
                    if slot >= 8 and lifecycle.consumed and not restarted:
                        el.terminate()
                        if el.wait(timeout=25) != 0:
                            raise RuntimeError("unclean EL shutdown")
                        processes.remove(("el", el))
                        el = launch("el-restart", el_command)
                        wait("EL restart", ready)
                        retained = rpc(url, "eth_getBlockByNumber", [head["number"], False])
                        if retained["hash"] != head["hash"]:
                            raise RuntimeError("EL lost its canonical head")
                        point["restart_verified"] = restarted = True
                print(point)
                trace.append(point)
                js(root / "trace.json", trace)
                if slot >= args.slots and point["height"] > 0:
                    if args.lifecycle and (not lifecycle.consumed or not restarted):
                        raise RuntimeError("missing request consumption or retained restart")
                    if args.slots >= 32 and not point["finalized"]:
                        raise RuntimeError("finality did not advance")
                    return
            time.sleep(0.5)
        raise TimeoutError("no beacon progress")
    finally:
        for _, p in reversed(processes):
            if p.poll() is None:
                p.terminate()
                try:
                    p.wait(timeout=20)
                except subprocess.TimeoutExpired:
                    p.kill()
                    p.wait()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--spec", type=Path, required=True)
    parser.add_argument("--lab", type=Path, default=PROJECTS/"eth2030-orbit-default/tools/orbit")
    parser.add_argument("--lighthouse", type=Path, default=PROJECTS/"lighthouse-orbit-default/target/debug/lighthouse")
    parser.add_argument("--bin", type=Path, default=ROOT/"target/debug")
    parser.add_argument("--slots", type=int, default=36, choices=range(1, 161))
    parser.add_argument("--lifecycle", action="store_true")
    parser.add_argument("--contiguous", action="store_true",
                        help="require one canonical execution block per slot for audit.py")
    args = parser.parse_args()
    if args.lifecycle and args.slots < 12:
        parser.error("use at least 12 slots for the lifecycle run")
    for name in ("bin", "lab", "spec", "lighthouse"):
        setattr(args, name, getattr(args, name).resolve())
    os.umask(0o077)
    parent = Path.home()/".cache/eth2030"
    parent.mkdir(parents=True, exist_ok=True)
    root = Path(tempfile.mkdtemp(dir=parent, prefix="ethrex-d04-"))
    print(root, flush=True)
    run(args, root)
