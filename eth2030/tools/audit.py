"""Reopen a stopped single-proposer lab's EL only. Verify its canonical history."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def audit(root, binary, lab):
    sys.path.insert(0, str(lab))
    from p3_beacon_devnet import port, rpc, wait

    net = root / "execution"
    manifest = json.loads((net / "orbit.json").read_text())
    trace = json.loads((root / "trace.json").read_text())
    end = trace[-1]["slot"]
    if trace[-1]["height"] != end:
        raise ValueError("expected a completed no-miss campaign")
    public = port()
    url = f"http://127.0.0.1:{public}"
    with tempfile.TemporaryDirectory() as temp:
        jwt = Path(temp) / "jwt.hex"
        jwt.write_text(os.urandom(32).hex())
        cmd = [binary, "--network", net / "genesis.json", "--orbit-manifest", net / "orbit.json",
               "--datadir", root / "el", "--p2p.disabled", "--http.addr", "127.0.0.1",
               "--http.port", str(public), "--authrpc.addr", "127.0.0.1", "--authrpc.port",
               str(port()), "--authrpc.jwtsecret", jwt]
        with subprocess.Popen(cmd, cwd=temp) as el:
            try:
                def height():
                    if el.poll() is not None:
                        raise RuntimeError("failed to reopen EL")
                    return int(rpc(url, "eth_blockNumber", []), 16)

                if wait("restart", height) != end:
                    raise ValueError("retained tip differs from trace")
                blocks = [rpc(url, "eth_getBlockByNumber", [hex(i), False]) for i in range(end + 1)]
                if blocks[0]["hash"] != manifest["execution_genesis_hash"]:
                    raise ValueError("wrong genesis")
                for i, block in enumerate(blocks):
                    if int(block["number"], 16) != i or (i and block["parentHash"] != blocks[i-1]["hash"]):
                        raise ValueError(f"broken parent link at {i}")
                    if int(block["timestamp"], 16) != manifest["genesis_time"] + 6*i:
                        raise ValueError(f"wrong timestamp at {i}")
                for t in trace:
                    if blocks[t["height"]]["hash"] != t["block"]:
                        raise ValueError(f"noncanonical snapshot at {t['slot']}")
                txfile = root / "transactions.json"
                txs = json.loads(txfile.read_text()) if txfile.exists() else []
                receipts = []
                for tx in txs:
                    receipt = rpc(url, "eth_getTransactionReceipt", [tx])
                    i = int(receipt["blockNumber"], 16)
                    if (receipt["status"] != "0x1" or tx not in blocks[i]["transactions"]
                            or receipt["blockHash"] != blocks[i]["hash"]):
                        raise ValueError(f"invalid receipt for {tx}")
                    receipts.append(dict(transaction=tx, height=i, to=receipt["to"], status=1))
                result = dict(genesis=blocks[0]["hash"], head=blocks[-1]["hash"],
                              canonical_links=end, snapshot_count=len(trace), receipts=receipts)
                print(json.dumps(result, indent=2))
                return result
            finally:
                if el.poll() is None:
                    el.terminate()
                    try:
                        el.wait(timeout=25)
                    except subprocess.TimeoutExpired:
                        el.kill()
                        el.wait()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("root", type=Path)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/debug/eth2030-ethrex")
    parser.add_argument("--lab", type=Path, default=ROOT.parent.parent / "eth2030-orbit-default/tools/orbit")
    args = parser.parse_args()
    os.umask(0o077)
    result = audit(args.root.resolve(), args.binary.resolve(), args.lab.resolve())
    (args.root / "audit.json").write_text(json.dumps(result, indent=2) + "\n")
