# Hegotá execution and PQ-Orbit compatibility

The [execution baseline](hegota.md) is `663571dfc` on the ETH2030 fork. The experiments use two separate chains and fresh test identities. Both use authenticated Engine endpoints on loopback with P2P disabled. The [public observations](pairing.json) contain hashes and counters only.

## Public request path

The ordinary Ethrex binary runs twice. One instance builds a payload. A second instance imports the same payload against its own database before the producer accepts it. Both must report VALID, return the same latest valid hash, adopt the same head, and reproduce the EIP-7685 commitment and receipt statuses. The test uses forkchoiceUpdatedV4, getPayloadV6 and newPayloadV5. Neither process advertises the D04 manifest method.

| Parent slot | Input and expected observation |
| --- | --- |
| 7 | Amsterdam payload with no requests. Its bid uses the Gloas request root at the boundary. |
| 8 | Hegotá activates. Submit the builder call before the validator call. Expect 0x05 then 0x06 with 140 and 104 record bytes respectively, plus one tag byte each. |
| 9–12 | Six new validator calls per block. Each request contains six 140-byte records after its tag. |
| 13 | Change one proof byte. Require a reverted receipt, with no registration. |
| 14 | An empty block must emit no duplicate record. |
| 16 | At the next minimal epoch boundary, compare the Heze to PQ upgrade in two implementations. |

The test reuses two public proof payloads from the [EF Hegotá devnet-0 bundle](https://github.com/ethereum/execution-specs/releases/tag/tests-hegota-devnet%40v0.1.0). It pins the registration fixture by digest. The isolated genesis uses chain ID 1 because the proof binds the chain ID. The fee payer is generated locally and funded at genesis. Lighthouse generates 24 additional pruned XMSS and VRF test identities with distinct histories and signs each registration at leaf zero. No live validator key is needed.

The Python harness drives the pinned [Heze and PQ reference](https://github.com/ethereum/consensus-specs/tree/fcf6be6872e91266d3b3d73228f8ffb652668c17). It constructs a minimal state and a controlled parent bid from each Engine result. The child processes the parent requests one slot later. The test distinguishes the EL requests hash from the CL SSZ root. It rejects incorrect bid commitments, reversed and duplicate request types, and a D04-only tag.

The Rust probe links the Lighthouse fork's `consensus/orbit` and `crypto/orbit` modules. It decodes the two record lists from the Engine bytes, checks the request SSZ and root, and applies the native registration functions to a reference state with just the non-registration parent effects applied. Wrong-source requests must leave the root unchanged. Replaying valid requests must be idempotent. The complete resulting state bytes and root must match the reference for every payload. Both implementations then upgrade the same Heze state at slot 16. The probe validates the native result and compares its entire serialization and root.

The test expects 25 registered validators and one registered builder. The 25 keep their XMSS and VRF material. Seven unregistered validators exit at epoch 2. Epochs 2 and 3 have the same 12-member core and four Orbit seats each. The observed rotation is recorded in the JSON.

## Live private control

The D04 run uses the separate product binary, Lighthouse beacon node and validator client, and a fresh 32-validator private network. An initial trace sampled height 35 at slot 36. Reopening the database showed canonical block 36. The optional `--contiguous` mode now waits up to four seconds for the EL at each observed slot, rejects persistent mismatches, and preserves default observation behavior on networks with missed slots. The stopped-chain audit checks every canonical link, timestamp, sampled hash and transaction receipt.

The repeat run completed 36 consecutive slots through height 36. It preserved the canonical head across the slot-8 restart. At slot 32 the validator count reached 33 and epoch 2 finalized. After shutdown the reopened EL verified 36 canonical links, all 37 snapshots including genesis, and both transaction receipts.

## Reproduce

Use the [paired lab prerequisites](../../README.md#run-a-private-chain) with the generated Python minimal modules in the selected checkout. For this run the Go lab was at `fb8bac8cb4087f511ea5ff274e2d5ac2b1d0d418`, the Lighthouse source was at `abbdc5e9cfad9db9b03d312fe24d1958dca5005b`, and the native D04 binary reported `v8.4.0-rc.0-1658d7d`. The Rust probe checks its source inputs against the pinned Lighthouse revision. Cargo builds the probe outside the repositories with the Lighthouse lockfile as its starting point and the same SSZ patches.

Run from the Ethrex root with `spec` and `deps` set as in the paired lab instructions.

```sh
export PYTHONPATH="$deps"
python_bin="$spec/.venv/bin/python"
lh="$(cd ../lighthouse-orbit-default && pwd)"
make -C tooling/ef_tests/engine hegota-vectors
cd eth2030
cargo build --locked
cargo build --locked -p ethrex --bin ethrex
"$python_bin" -B tools/test_pairing.py
"$python_bin" -Bu tools/hegota.py --spec "$spec" --lighthouse "$lh"
"$python_bin" -Bu tools/paired.py --spec "$spec" --slots 36 --lifecycle --contiguous
# Set run_dir to the first line printed by paired.py.
"$python_bin" -Bu tools/audit.py "$run_dir"
```

Keep the private run directories outside Git. A rerun creates different identities, genesis hashes and state roots. Compare the two implementations within each run.

## Remaining boundary

The public experiment drives selected consensus transitions with a test controller. The existing Lighthouse beacon-node EIP-8483 request types in `consensus/types/src/pq/registrations.rs` expect 64/32-byte PQ material. The separate Heze preparation types used here expect 72/36 bytes. Do not truncate those fields or reuse the D04 manifest to bridge the formats. A live public beacon node still needs the matching schema and fork dispatch, full bid and block validation, and a continuous transition into PQ consensus. Independent peer gossip and public-chain finality remain untested. Private D04 finality does not establish those properties.
