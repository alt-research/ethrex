# ETH2030 on Ethrex

## Private D04 execution

- [x] Preserve upstream revision, isolate the product build and smoke-test the node.
- [x] Verify SDK023 XMSS with validator, builder and voluntary exit vectors.
- [x] Execute D04 bytecode in LEVM and reproduce EIP-6110 and EIP-7685 commitments.
- [x] Check ordering, invalid requests, queue limits, unconfigured process isolation and manifest identity.
- [x] Build and import Amsterdam payloads, test sibling reorgs and reject changed commitments.
- [x] Run EL, BN and VC together, submit preregistration and deposit transactions, verify registry growth, restart the EL and verify receipts.
- [ ] Submit ordinary transfers and builder admission on the paired chain. Observe finalized activation, new-key duties, voluntary exit and withdrawal to the intended wallet.
- [ ] Compare Go and Ethrex genesis headers, gas accounting, requests, BAL, receipts and post-state on identical fixtures. Include side branches, cold sync, crash recovery, retained CL and VC histories.

## PQ-Orbit protocol

- [ ] Select a separate public profile. Pin [EIP-8558](https://github.com/ethereum/EIPs/pull/12904), [the consensus rules](https://github.com/ethereum/consensus-specs/tree/db79612ac83480ac57630f7dd2828418689a12c7) and the SDK with compatible EELS, sys-asm and SSZ vectors.
- [ ] Test EIP-8483 Heze registration, validator and builder queues, proof of ownership, key migration, late join, exit and fork boundaries. Preserve D04 identity and histories.
- [ ] Compare typed signature roots, total and slashing limits, rewards, leakage, churn, churn-driven core selection, rotation and finality against the new consensus vectors.
- [ ] Validate PTC deadlines, gossip, automatic fork choice, payload withholding, partition recovery, conflicting branches and minority recovery with independent Lighthouse peers.
- [ ] Measure 6,144 core plus 2,048 orbit attesters, missed slots, consolidation, bandwidth, CPU, storage growth and recovery on a mixed fleet.

## Remaining ETH2030 parity

- [ ] Diff FrameTx and EIP-8288 account validation, leanSPHINCS, wallet recovery, execution proofs and proof aggregation against the Go implementation.
- [ ] Qualify FOCIL, ePBS, BAL, Engine versions, JSON-RPC and historical sync with the intended fork combination.
- [ ] Build repeatable Linux images and CI. Publish compatibility and performance evidence before considering any default switch.

## Chinese engineering documentation

- [x] Map architecture, custody and product boundaries to implementation files.
- [x] Document the frozen manifest, queue encoding and consensus lifecycle.
- [x] Verify operator commands, evidence interpretation and recovery limits.
- [x] Separate public profile migration, interoperability and performance gates.
- [x] Check links, code examples, evidence summaries and Rust regression tests.
