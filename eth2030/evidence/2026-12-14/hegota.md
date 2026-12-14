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
