# ETH2030 on Ethrex

## Ethrex development history

- [x] Reconstruct the upstream release, main and devnet history from primary sources.
- [x] Map the upstream implementation and review sequence to ETH2030 with independent checks.
- [x] Verify the upstream references, local build and regression tests.

## Hegotá devnet-0 execution

- [x] Pin upstream and verify the official base and Hegotá fixture archives.
- [x] Run state, blockchain, Engine and strict Engine on unmodified upstream.
- [x] Integrate the upstream test tooling and execution changes in stages after the baseline passes.
- [x] Verify the integrated EF suites, request isolation and product regressions.

## Hegotá and PQ-Orbit pairing

- [x] Publish the qualified EL baseline and verify the remote default branch.
- [x] Run the native Lighthouse Orbit lifecycle against the merged EL with fresh test identities.
- [x] Exercise the public Hegotá transition over authenticated Engine RPC and compare registration handling against Heze.
- [x] Verify the public/private boundary, record the results and document any remaining gaps.

## Upstream Hegotá integration

- [x] Reproduce the upstream EF suites on `0972f6abe` and record case IDs, counts and skips separately from D04.
- [x] Compare the product workspace to the PR base and the pinned upstream reference. Verify Frame execution, fee accounting and public registration queues.
- [x] Run the fork transition, standard and strict Engine suites on the integrated execution layer.
- [x] Check actual Engine output with the Heze reference and the detached Lighthouse Orbit module.
- [ ] Wire the 72/36-byte preparation schema into a separate live beacon-node fork profile. Run independent CL peers across activation, verify canonical registration consumption, and observe public PQ finality.

## December 14 research review

- [x] Trace historical Go, Lighthouse and Ethrex findings to versioned evidence.
- [x] Check the EF roadmap, ACD decisions, devnet profiles and open specification changes.
- [x] Document implementation priorities, unresolved choices and measurable acceptance criteria.
- [x] Check the research findings and verify the local product build and tests.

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

## Documentation

- [x] Keep project documentation in English and maintain Chinese-language material outside the repository.
