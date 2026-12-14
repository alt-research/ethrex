# ETH2030 on Ethrex

[中文产品手册](docs/zh-CN/README.md) · [协议与接口](docs/zh-CN/02-protocol.md) · [构建与联调](docs/zh-CN/03-runbook.md) · [验收证据](docs/zh-CN/04-evidence.md) · [交付路线](docs/zh-CN/05-roadmap.md)

This experimental Rust execution client runs **fresh private D04 networks** with the Lighthouse Orbit beacon node and native validator client. The EL operates on public data. Lighthouse owns the validator keys, scheduling, SSZ transitions, fork choice and finality. Test funds only.

## Build and test

From this directory, with Rustup and the upstream native build prerequisites installed, run

```sh
cargo build --locked
cargo test --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
```

The nested workspace pins lean-pq independently of upstream L2 and prover releases. The two commands produced are `target/debug/eth2030-ethrex` and `target/debug/orbit-genesis`. Run tests from here to use the product toolchain. Fetching dependencies requires network access on a fresh machine.

## Run a private chain

The lab starts one EL, one BN and one VC with 32 fresh authorities. It uses the Python reference to create genesis and inspect BeaconState. The native VC proposes blocks and signs duties. The default 36-slot run takes about four minutes. The lifecycle variant also funds a fresh test account, provisions a new pending identity, submits the ownership and deposit transactions, observes CL consumption and restarts the EL against its original database.

Use a clean [consensus-specs checkout](https://github.com/ethereum/consensus-specs/tree/fcf6be6872e91266d3b3d73228f8ffb652668c17) at that exact revision with generated minimal PQ and Heze Python modules installed in its virtual environment. The lab imports the Go product's Python fixtures and invokes the Lighthouse fork built with its Orbit runtime. Neither is required by the Rust build or tests. Defaults assume these two sibling checkouts.

- `../eth2030-orbit-default/tools/orbit` at Go revision `4be54064c6334db76faf79f19b1c29d654061b12`
- `../lighthouse-orbit-default/target/debug/lighthouse` reporting `v8.4.0-rc.0-1658d7d`

Override their paths with `--lab` and `--lighthouse`. The optional lifecycle dependency can be installed in a separate directory without modifying the frozen environment.

```sh
spec="$HOME/.cache/eth2030/orbit-d01-20261211/repo-head"
python_bin="$spec/.venv/bin/python"
deps=$(mktemp -d)
uv pip install --python "$python_bin" --target "$deps" --no-deps eth-keys==0.7.0
PYTHONPATH="$deps" "$python_bin" -Bu tools/paired.py --spec "$spec" --slots 36 --lifecycle
```

Each invocation creates a private directory under `~/.cache/eth2030`, prints its path and stops the child processes when done. Keep the signing history and retained anchors together. Never reuse these finite test identities on another chain. Only the public slot trace and transaction hashes belong in evidence. The lab has one authority process and a controlled head selection policy. It cannot establish independent quorum behavior or adversarial network safety.

## Start the EL separately

Supply the CL genesis time in seconds and the exact 32-byte genesis validators root as lower-case hex prefixed by 0x. Use the resulting EL genesis hash in the beacon anchor. The output directory must be new. The optional `--fund` address receives 100 test ETH at genesis. Share the JWT file only with the matching local consensus service.

```sh
target/debug/orbit-genesis --output network --genesis-time "$GENESIS_TIME" \
  --genesis-validators-root "$GENESIS_VALIDATORS_ROOT"
target/debug/eth2030-ethrex --network network/genesis.json \
  --orbit-manifest network/orbit.json --check-orbit
target/debug/eth2030-ethrex --network network/genesis.json \
  --orbit-manifest network/orbit.json --datadir ./data --p2p.disabled \
  --authrpc.jwtsecret "$JWT_FILE" --http.addr 127.0.0.1 --authrpc.addr 127.0.0.1
```

The server defaults to full sync. Persistent databases live under a subdirectory named for the manifest digest. An identity change creates a different database namespace. The binary rejects built-in networks, dev mining, skipped genesis checks, other fork schedules, altered system contracts and an allocation at the verifier address. A separate process is required per profile. The ordinary Ethrex entrypoint never installs D04.

## Protocol boundary

| Layer | Implementation |
| --- | --- |
| Shared identity | Strict manifest v2, minimal 8-slot epochs at 6 seconds, default core 12 and orbit 4, genesis activation, execution proof disabled |
| Authenticated Engine | Private `engine_getOrbitManifestV1`, forkchoiceUpdatedV4, getPayloadV6 and newPayloadV5 including Amsterdam BAL |
| Signature | [lean-pq SDK023](https://github.com/leanEthereum/leanVM/tree/c61a17c4349fc810cb3715cf6d7ae71a871da365) in-process XMSS verification at suffix 85a4, 150000 gas for a 36-byte key, 36-byte message and 1894-byte signature |
| Queues | 85b7 validator preregistration, 85b8 builder preregistration and 85b9 voluntary exit. Tags 7, 8 and 9 use records of 104, 68 and 36 bytes, capped at 64, 4 and 16 per block |
| Deposits | Canonical deposit contract and [EIP-6110](https://eips.ethereum.org/EIPS/eip-6110) event extraction under tag 0 |
| Commitment | [EIP-7685](https://eips.ethereum.org/EIPS/eip-7685) ordering and empty-list omission with independent hash checks on build and import |

The contract sources and raw artifacts come from `pkg/core/orbitrequests/contracts` in the pinned Go checkout. The canonical CC0 deposit source is from [solidity-deposit-contract](https://github.com/ethereum/solidity-deposit-contract/tree/5bf2741b50c58b844225f89018041c5d54726f8e). The locked digest covers the exact concatenation of runtimes023.json and deposit.json. The public vectors come from `pkg/core/orbitrequests/testdata` and `docs/plans/pq-orbit/fixtures/d04`.

These addresses, gas costs, ownership domains and manifest RPC are specific to D04. Matching the Go fixtures establishes shared formats. This build uses its own Amsterdam genesis, so joining an existing Go chain requires separate header and state-root parity tests. The public [EIP-8558 work](https://github.com/ethereum/EIPs/pull/12904), Heze migration, key replacement and broader ETH2030 features remain separate acceptance targets in [CHECK.md](../CHECK.md).

## Verify a completed run

Use the same Python environment as the lab, including its py_lean_pq module.
After the lab stops, the following command starts only the EL, verifies a no-miss
canonical history against the slot trace, checks any transaction receipts and
writes `audit.json` into the run directory. It stops the EL before returning.

```sh
"$python_bin" -B tools/audit.py "$RUN_DIRECTORY"
```
