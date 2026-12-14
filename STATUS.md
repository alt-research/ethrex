# ETH2030 on Ethrex

## 2026-12-14 · Hegotá and Orbit pairing

The [pairing report](eth2030/evidence/2026-12-14/pairing.md) covers two
isolated EL instances, eight payloads across activation and native Orbit
state comparisons against the Heze and PQ reference. The upgrade retained
25 validator registrations and one builder registration. The 12 core
members stayed fixed, and three of four Orbit seats changed between
epochs 2 and 3. The native D04 control reached finalized epoch 2 with
33 validators. The public beacon-node schema and live fork transition
remain open.

## 2026-12-14 · Hegotá devnet-0 integration

The [unmodified EF control](eth2030/evidence/2026-12-14/hegota.md) passed all
four execution suites. Merge `bde3e455f` brings upstream `0972f6abe` onto
ETH2030 after the D04 genesis freeze. Two failing EIP-8141 fixtures exposed
a slot warmth rollback error during integration. The fix passed all 231
Frame Blockchain files. The locked product build and nine product tests
passed, including the two-block EIP-8483 dequeue and D04 isolation tests.

The final combined suites matched the control. State passed 107,875 cases,
Blockchain passed 18,456 files, and Engine passed 122,331 cases in each of
normal and strict modes. All Hegotá file and case-ID digests matched.
The four library suites passed 1,023 tests and the filtered integration
suite passed 269. Live public consensus-client pairing remains open.

## 2026-12-14 · Hegotá devnet-0 control

The [pinned upstream control](eth2030/evidence/2026-12-14/hegota.md)
passed the focused State, Blockchain and Engine runs, including strict
Engine validation. The D04 generator now selects Amsterdam contracts by
fork. Its pre-integration genesis and manifest are covered by a fixed
regression test. All eight local product tests passed before the port.

## 2026-12-14 · Ethrex development history

The upstream review covered test infrastructure, VM adoption, fork tracking, Hegotá integration
and release qualification. Across 42 merge previews, the first Frame
revision (`ec4265e95`) accounted for 10 conflict paths on both baselines.
The first EIP-8483 revision (`9f9aa6ae5`) added the requests path on
`7e8b5db`. Verified the commands against the pinned Makefiles. Formatting,
locked build and seven product tests passed. No protocol or CI changes
were made. Upstream EF suites and multi-client qualification remain pending.

## 2026-12-14 · EF roadmap and historical evidence review

The protocol review compared the Hegotá devnet-0 baseline, PQ Orbit proposals and private D04.
A read-only merge preview against upstream `0972f6a` identified 10 conflict
paths on `fc79886` and 11 on `7e8b5db`. No upstream change was merged.

Offline replay of the Go/Lighthouse evidence at Go `a6b943f6` verified
6,549 SDK checks across seven bundles. Strict coverage on three windows
still failed for 52 of 2,549 PTC duties (exit 3). The four SSZ container
samples had equal bytes and different roots. These results are separate
from the Rust product build and seven passing local tests. No new network
was launched and no release profile changed.

## 2026-12-14 · Documentation

The [English runbook](eth2030/README.md) is the in-repository entry point for the Rust client. Localized material is maintained outside the repository.

## 2026-12-14 · Fork development branch

Use [alt-research/ethrex@eth2030](https://github.com/alt-research/ethrex/tree/eth2030)
as the base for ETH2030 changes and pull requests. The initial merge preserves
the fork's `main` at `fc79886` and the existing client and D04 evidence
through `38a1476`. The recorded devnet runs below refer to their original builds.

## 2026-12-14 · Runbook verification

A third fresh network ran the committed client at `7635811` with Lighthouse
`v8.4.0-rc.0-1658d7d`. The Go lab tree was unchanged between `4be54064` and
the checkout used here at `73c8a9b0`. Formatting, build, seven tests and Clippy passed.

The [new trace](eth2030/evidence/2026-12-14/runbook/trace.json) records a successful
EL restart at slot 8, growth from 32 to 33 registry entries at slot 32 and finalized
epoch 2. The EL sample at slot 30 was one block behind and caught up at slot 31.
The [reopen audit](eth2030/evidence/2026-12-14/runbook/audit.json) verified 36 links,
37 sampled heads and two successful receipts. The new authority was never started
for ordinary duties. The first two runs are described separately below.

## 2026-12-14 · Private D04 milestone

This branch adds a separately built Rust L1 product based on lambdaclass/ethrex
`00d33a6802f079ef16293e61c42980dbcd8b8a45`. See the [runbook](eth2030/README.md)
and [remaining work](CHECK.md). The existing Go client and Lighthouse source trees are unchanged.

### Evidence

On Apple Silicon, the product build, formatting, Clippy with warnings denied and
seven Rust tests passed. The tests include 15 cross-language manifest cases,
real SDK023 validator, builder and exit vectors, canonical deposit byte checks,
invalid inputs, a forged request commitment, capped queue carry-over, BAL import,
authenticated Engine round trips, a switch between competing L1 blocks and an
unconfigured process using the same chain ID.

Two separate loopback networks each ran one Ethrex EL, one Lighthouse BN and one
native VC controlling 32 initial validators. The minimal preset used 6-second slots,
8-slot epochs, 12 core and 4 rotating voters. Both reached slot 36, EL height 36 and
finalized epoch 2. All processes stopped. Each EL was reopened separately after the
run and all 36 canonical parent links, timestamps and 37 observed head hashes were verified.

| Run | Evidence |
| --- | --- |
| Fresh genesis | [Slot trace](eth2030/evidence/2026-12-14/baseline/trace.json) and [reopen check](eth2030/evidence/2026-12-14/baseline/audit.json) |
| Fresh pending identity | [Slot trace](eth2030/evidence/2026-12-14/lifecycle/trace.json) and [reopen check with receipts](eth2030/evidence/2026-12-14/lifecycle/audit.json) |

In the second run the EL included preregistration at block 1 and a 32 test ETH deposit at
block 3. Lighthouse reflected the preregistration at slot 2 and consumed it at slot 4.
The EL restarted against the same database at slot 8. At slot 32 the pending count fell
to zero and the registry grew from 32 to 33. EL samples at slots 30 and 32 were one
block behind the BN and caught up at the following sample. Both receipts persisted.

The two campaigns used the development binary during implementation. The final binary
reopened both databases after tightening chain-configuration checks. The public evidence
contains no keys or signing records. Registry admission is the last observed step for
the new identity. Its activation, finalized duties and exit are unverified. Head selection
was controlled. No mainnet, general fork-choice, PQ account or proof claim follows from these runs.
