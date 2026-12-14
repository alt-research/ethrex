# Hegotá devnet-0 execution tests

## Inputs

The control is the unmodified [Ethrex devnet commit](https://github.com/lambdaclass/ethrex/tree/0972f6abe56973b7289955389346fa4cb6d45eec). It pins [8141](https://github.com/ethereum/EIPs/blob/2a8d5a4662/EIPS/eip-8141.md), [7851](https://github.com/ethereum/EIPs/blob/3e077bf4a72708a04cf0afeb98eabf66eeabe190/EIPS/eip-7851.md), [8151](https://github.com/ethereum/EIPs/blob/78597b809ff30dec636687e60885710b3d227972/EIPS/eip-8151.md) and [8483](https://github.com/ethereum/EIPs/blob/03b1c726/EIPS/eip-8483.md). These are devnet rules. Later changes to registration fees or ownership proofs require separate vectors.

| Ethereum execution-specs release | Archive | SHA-256 verified against release assets |
| --- | --- | --- |
| [tests@v21.0.2](https://github.com/ethereum/execution-specs/releases/tag/tests%40v21.0.2) | `fixtures.tar.gz` | `e2fa7ea2ea516459f9ab92284b2927892f318f4e1f78ca802cb05a6c3b479ed9` |
| [tests-hegota-devnet@v0.1.0](https://github.com/ethereum/execution-specs/releases/tag/tests-hegota-devnet%40v0.1.0) | `fixtures_hegota-devnet.tar.gz` | `481361a8c4e6accde005a3bf47bd14576a31c9dc331aa5d7bc9533c41a6e1f39` |

State also uses ethereum/tests v17.0 (`81862e48`) with legacytests `b3f67fe9`. Blockchain uses legacytests `1f581b8c`. For state the overlay contains only `for_bogota`. Blockchain and Engine overlay six subtrees, including the Amsterdam transition and BPO changes. The two archives were downloaded once, checked, and reused for extraction. Both runs use native arm64 macOS and the pinned nightly-2026-11-30 toolchain. Use a clean checkout for each run with no cached state report. From the checkout root run:

```sh
export CARGO_BUILD_JOBS=7 RUST_TEST_THREADS=6 RAYON_NUM_THREADS=7
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
make -C tooling/ef_tests/state test-levm
make -C tooling/ef_tests/blockchain test-levm
make -C tooling/ef_tests/engine test
make -C tooling/ef_tests/engine test-strict
```

These build settings reduce link time. Strict Engine checks the reported reason for rejected payloads. Timing comparisons are outside this test.

## Upstream Hegotá subset

| Suite | JSON files | Cases in those files | Observed result |
| --- | ---: | ---: | --- |
| State | 2,958 | 28,498 | 28,498 passed |
| Blockchain | 3,539 | 38,684 | 3,539 files passed |
| Engine | 3,542 | 38,733 | 38,733 passed |
| Strict Engine | 3,542 | 38,733 | 38,733 passed |

The focused run used the upstream state harness with `--forks Bogota --summary` and the blockchain and Engine harnesses with the path filter `bogota`. The JSON totals independently count top-level entries. Blockchain reports results per file. None of the Hegotá case names matched its named exclusions. Engine reported zero skipped or filtered cases inside the selected files. Strict mode repeats the same cases.

## D04 control

Before integration, at `948984e1`, the D04 generator for chain 31580, time 1770000000, validators root 32 bytes of 0x22, core 12, orbit 4 gave genesis hash `0xbea7626f22f6ff7ca6e71583129531c7b8d9ace3064ca768f9098cbd91fc8f13` and manifest digest `df6bdfdc70af60952ee0b9df323ee3e9c882388be0e4c35c274d6f45dd6583b1`. The regression test fixes both outputs. D04 is restricted to Amsterdam with private queues 7–9. Hegotá adds public registration requests 5 and 6 and must not expand the D04 allocation.

## Control and integration

The unmodified control passed State (107,875 cases), Blockchain (18,456 files), Engine and strict Engine (14,198 files, 122,331 cases per run). Both Engine runs reported zero skipped and zero filtered fixture cases. The timing-only Engine unit test `bench_backends_100` is ignored by its harness. The standard upstream legacy exclusions remain in place.

The local merge `bde3e455f` has parents `96f6a7256` and `0972f6abe`. It keeps the post-divergence VM optimizations, transaction admission and P2P announcement code. Public registration requests are fork-gated. The private D04 profile stays on Amsterdam, with a fixed genesis and a separate verifier.

### Final combined suites

| Official fixture runner | Control | ETH2030 | Unit |
| --- | ---: | ---: | --- |
| State | 107,875 / 107,875 | 107,875 / 107,875 | Cases |
| Blockchain | 18,456 / 18,456 | 18,456 / 18,456 | Files |
| Engine | 122,331 / 122,331 | 122,331 / 122,331 | Cases in 14,198 files |
| Strict Engine | 122,331 / 122,331 | 122,331 / 122,331 | Same cases with exception matching |

All four candidate runs completed with zero failures. The final State run started without a report cache. Both Engine modes reported zero skipped and zero filtered fixture cases. The combined suite includes the Hegotá overlay, the Amsterdam transition, and the BPO changes where applicable. The product tests and fixture counts are separate.

### Input identity

For each runner, sort the JSON paths in the overlaid `for_*bogota*` trees. For each file, append its UTF-8 relative path, one zero byte and the raw SHA-256 digest of the file to a SHA-256 stream. Paths are relative to `vectors/state_tests` for State and `vectors/eest` for the other two runners. All three digests matched between the control and the candidate.

| Runner | SHA-256 of paths and file digests |
| --- | --- |
| State | `e4c7641c27739c2637a0a82e3aeb235410b7b1d6def6939687ad1b020c7f6a8c` |
| Blockchain | `0ea938562b36d0a141bdd963ab4203db2b124d3de86d78ad6315e579b216672e` |
| Engine | `235e8ee53c6ee661c6a5c08afb7cbbbf41077e0705479b8059a3faa2e023ffdb` |

The case inventories also matched. For each file in the same order, sort its top-level JSON keys and hash the UTF-8 rows `relative_path<TAB>case_id<LF>`. The IDs include the parametrized fork and test variant.

| Runner | IDs | SHA-256 of sorted inventory |
| --- | ---: | --- |
| state | 28,498 | `813d5a425ddde3f35c3aaa0e8674aa93b95004ca24eac5b276ce145ebb71954c` |
| blockchain | 38,684 | `d657241c93242d0dfd14eef6e8b59e07a76a93a2bf86c74fca4e35d07d9cfadc` |
| engine | 38,733 | `5ac5c12a5d1925dea21fcf30ffb3e3bfe6570caa098a20e975d05400a3126923` |

### Regression discovered during integration

The first combined Blockchain run failed two files, `hasclaim/hasclaim_after_reverted_execution.json` and `warmth/storage_key_warmth_carry_to_next_frame.json`. The first State run was stopped after seven failures. A rolled-back batch left a storage key warm in the optimized database. The next frame paid a warm read cost and the sender's balance was 14,000 wei above the fixture expectation. The VM now restores both the substate journal and the database's per-transaction slot metadata on rollback. The focused rerun passed all 231 EIP-8141 Blockchain files.

```sh
(cd tooling/ef_tests/blockchain && cargo test --profile release-fast --test all -- eip8141_frame_transactions)
(cd eth2030 && cargo fmt --check && cargo build --locked && cargo test --locked)
```

The product regression seeds one record in each public EIP-8483 predeploy using the upstream Hegotá genesis with chain ID 31580. It verifies the ordered bytes of requests 5 and 6, imports the payload and checks that the second block emits no duplicates. This checks dequeue and import. It bypasses registration admission by seeding the queues. A separate test process installs the D04 profile and checks its Hegotá gate.

## Local regression coverage

```sh
export CARGO_PROFILE_DEV_DEBUG=0 RUST_TEST_THREADS=5
cargo test --locked -p ethrex-test --test ethrex_tests --features c-kzg -- eip8141 eip8483 eip7851 eip8151 frame
cargo test --locked --lib -p ethrex-p2p -p ethrex-levm -p ethrex-common -p ethrex-blockchain --no-fail-fast
```

| Scope | Passed | Notes |
| --- | ---: | --- |
| Filtered integration tests | 269 | 1,335 tests outside the selection |
| Blockchain library | 321 | Includes Frame replacement fee budgets |
| Common library | 275 | Includes independent Frame receipt encoding for both gas dimensions |
| LEVM library | 212 | Includes substate and pooled execution tests |
| P2P library | 215 | Includes proof frame byte accounting |
| ETH2030 product | 9 | Includes authenticated Engine round trip and public/private fork isolation |

The P2P integration regression compares the eth/71 and eth/72 announcement sizes with the encoded network response for a Frame transaction with blobs. It checks the full sidecar and the absence of a type-3 cell mask. The frame fee and receipt follow-up changes in `8927ca144` only update unit tests.

## Qualification boundary

This is a native, stateful execution-layer result against the pinned devnet rules. See [upstream scope notes](../../../docs/hegota-devnet-0.md#known-scope-notes--limitations) for the stateless SSZ, guest execution and paymaster gaps. A separate live CL pairing must verify the Engine handshake, the transition, and registration request consumption before a network trial. The D04 tests have their own chain configuration and do not exercise PQ-Orbit consensus, validator rotation or finality.
