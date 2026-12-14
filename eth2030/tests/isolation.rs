//! Separate process with no installed Orbit profile, like ordinary Ethrex.
use eth2030_ethrex::genesis;
use ethrex::initializers::init_store;
use ethrex_blockchain::{
    Blockchain, BlockchainOptions,
    payload::{BuildPayloadArgs, create_payload},
};
use ethrex_common::{
    Address, H256, U256,
    types::{Fork, Genesis},
};
use ethrex_vm::{orbit, system_contracts::system_contracts_for_fork};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn same_chain_id_does_not_activate_orbit() -> eyre::Result<()> {
    let mut g = genesis(31580, 1770000000, H256::repeat_byte(0x22))?;
    g.alloc.retain(|address, _| {
        system_contracts_for_fork(Fork::Amsterdam).any(|c| c.address == *address)
    });
    assert!(orbit::active(g.config.chain_id.into(), Fork::Amsterdam).is_none());
    assert!(orbit::manifest(g.config.chain_id).is_none());
    let args = block_args(&g);
    let store = init_store("memory", g).await?;
    let chain = Blockchain::new(store.clone(), BlockchainOptions::default());
    let result = chain.build_payload_with_transactions(
        create_payload(&args, &store, Default::default())?,
        vec![],
    )?;
    assert!(result.requests.iter().all(|r| r.is_empty()));
    chain.add_block_pipeline(result.payload, result.block_access_list.map(Into::into))?;
    Ok(())
}

fn block_args(g: &Genesis) -> BuildPayloadArgs {
    BuildPayloadArgs {
        parent: g.get_block().hash(),
        timestamp: g.timestamp + 6,
        fee_recipient: Address::zero(),
        random: H256::zero(),
        withdrawals: Some(vec![]),
        beacon_root: Some(H256::zero()),
        slot_number: Some(1),
        version: 6,
        elasticity_multiplier: 2,
        gas_ceil: g.gas_limit,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hegota_drains_only_public_pq_queues() -> eyre::Result<()> {
    use ethrex_vm::system_contracts::{
        BUILDER_PQ_REGISTRATION_REQUEST_PREDEPLOY_ADDRESS as BUILDER,
        VALIDATOR_PQ_REGISTRATION_REQUEST_PREDEPLOY_ADDRESS as VALIDATOR,
    };
    let mut g: Genesis =
        serde_json::from_str(include_str!("../../fixtures/genesis/l1-hegota.json"))?;
    // Keep the D04 chain ID to test that fork selection is independent of it.
    g.config.chain_id = 31580;
    assert!(orbit::active(g.config.chain_id.into(), Fork::Hegota).is_none());
    // Seed one record per real predeploy, after admission. EIP-8483 uses
    // slots 2/3 for head/tail, then a sender and 4 or 3 words of key data.
    for (contract, kind, words) in [(VALIDATOR, 5u8, 4), (BUILDER, 6u8, 3)] {
        let storage = &mut g.alloc.get_mut(&contract.address).unwrap().storage;
        storage.insert(3.into(), U256::one());
        storage.insert(4.into(), U256::from_big_endian(&[kind; 20]));
        for slot in 5..5 + words {
            storage.insert(slot.into(), U256::from_big_endian(&[kind + 10; 32]));
        }
    }
    let mut args = block_args(&g);
    let store = init_store("memory", g).await?;
    let chain = Blockchain::new(store.clone(), BlockchainOptions::default());
    for slot in 1..=2 {
        let result = chain.build_payload_with_transactions(
            create_payload(&args, &store, Default::default())?,
            vec![],
        )?;
        let records: Vec<_> = result
            .requests
            .iter()
            .filter(|r| !r.is_empty())
            .map(|r| r.0.to_vec())
            .collect();
        if slot == 1 {
            assert_eq!(
                records,
                vec![
                    [vec![5], vec![5; 20], vec![15; 48 + 72]].concat(),
                    [vec![6], vec![6; 20], vec![16; 48 + 36]].concat(),
                ]
            );
        } else {
            assert!(records.is_empty());
        }
        args.parent = result.payload.hash();
        args.slot_number = Some(slot + 1);
        args.timestamp += 6;
        chain.add_block_pipeline(result.payload, result.block_access_list.map(Into::into))?;
    }
    Ok(())
}
