# ETH2030 on Ethrex

The first interoperability target is the ETH2030 Orbit D04 private network.
Use the existing Lighthouse Orbit BN/VC as the consensus implementation.
Track the public EIP drafts independently of that network.

- [ ] Preserve the upstream revision, isolate the product build and smoke-test the node.
- [ ] Verify SDK023 XMSS on real validator, builder and exit vectors.
- [ ] Execute D04 queue bytecode in LEVM, drain queues and reproduce EIP-7685 commitments.
- [ ] Check encoding and rejection at Engine boundaries and standard Ethereum isolation.
- [ ] Exercise payload build and import on a fresh chain, validate genesis contracts.
- [ ] Run paired EL/CL/VC, transfers, deposits, exits, reorg and retained restart.
- [ ] Test public Heze registration and fork migration against pinned cross-client fixtures.
- [ ] Validate core-only finality, PTC deadlines, fork choice and gossip with Lighthouse.
- [ ] Measure 8,192 attesters, missed slots, consolidation and recovery on a mixed fleet.
- [ ] Reconcile FrameTx, leanSPHINCS, proof aggregation and remaining Go features.
