"""Drive a single fresh D04 registration and deposit, then inspect actual BeaconState."""
import json
import os

import rlp
from eth_keys import keys
from eth_utils import keccak
from d04_contract_lab import DEPOSIT, credentials, deposit_calldata
from p3_beacon_devnet import http, js, rpc


class Lifecycle:
    def __init__(self, root, lighthouse):
        self.root = root
        self.cli = [lighthouse, "orbit-validator"]
        self.wallet = keys.PrivateKey(os.urandom(32))
        self.address = self.wallet.public_key.to_canonical_address()
        self.wc = credentials(1, self.address)
        self.consumed = False
        self.transactions = []

    def send(self, to, data, amount):
        tx = [len(self.transactions), 2_000_000_000, 3_000_000, bytes.fromhex(to[2:]), amount, data]
        sig = self.wallet.sign_msg_hash(keccak(rlp.encode(tx + [31580, 0, 0])))
        raw = rlp.encode(tx + [31580 * 2 + 35 + sig.v, sig.r, sig.s])
        txid = rpc(self.url, "eth_sendRawTransaction", ["0x" + raw.hex()])
        if txid != "0x" + keccak(raw).hex():
            raise RuntimeError("unexpected transaction hash")
        self.transactions.append(txid)
        js(self.root / "transactions.json", self.transactions)

    def start(self, call, url, cl, spec, config):
        self.url, self.cl, self.spec = url, cl, spec
        new = self.root / "pending"
        call("generate-pending", self.cli + ["generate", "--directory", new, "--count", 1,
            "--first-leaf", 1, "--last-leaf", 255, "--vrf-last-slot", 255,
            "--withdrawal-credentials", "0x" + self.wc.hex()])
        work = self.root / "pending-work"
        work.mkdir()
        conf = self.root / "pending.json"
        cfg = json.loads(config.read_text())
        cfg.update(keys=str(new / "keys.json"), work=str(work))
        js(conf, cfg)
        call("enroll-pending", self.cli + ["enroll-pending", "--config", conf])
        public = json.loads((new / "public.json").read_text())[0]
        pk = public["public_key"]
        self.pk = bytes.fromhex(pk[2:])
        self.vrf = bytes.fromhex(public["vrf_root"][2:])
        call("preregister", self.cli + ["contract-request", "--config", conf,
            "--public-key", pk, "--kind", "validator-preregistration"])
        req = json.loads((work / "requests" / f"validator-preregistration-{pk[2:]}.json").read_text())
        self.send(req["address"], bytes.fromhex(req["calldata"][2:]), 1)

    def observe(self, point):
        headers = {"Authorization": "Bearer " + (self.root / "control.hex").read_text(),
                   "Content-Type": "application/json"}
        snap = http(self.cl, "/lighthouse/orbit/control", b'{"action":"validator_snapshot"}', headers)
        raw = bytes.fromhex(snap["state_ssz"][2:])
        if raw[0] != 16:
            raise RuntimeError("expected D04 anchor variant")
        state = self.spec.BeaconState.decode_bytes(raw[1:])
        registered = [p for p in state.validator_preregistrations if bytes(p.pubkey) == self.pk]
        pending = [p for p in state.pending_deposits if bytes(p.pubkey) == bytes(12)+self.pk]
        point.update(preregistered=len(registered), pending=len(pending), validators=len(state.validators))
        if registered and len(self.transactions) == 1:
            if len(registered) != 1 or bytes(registered[0].vrf_root) != self.vrf or bytes(registered[0].withdrawal_credentials) != self.wc:
                raise RuntimeError("wrong validator registration")
            data = deposit_calldata(self.pk, self.wc, self.vrf, 32*10**9)
            self.send(DEPOSIT, data, 32*10**18)
        if pending and not self.consumed:
            if registered or len(pending)!=1 or int(pending[0].amount)!=32*10**9:
                raise RuntimeError("preregistration was not consumed exactly once")
            for tx in self.transactions:
                receipt = rpc(self.url, "eth_getTransactionReceipt", [tx])
                if receipt["status"] != "0x1":
                    raise RuntimeError("transaction failed")
            self.consumed = True
