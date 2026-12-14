//! Separate process with no installed Orbit profile, like ordinary Ethrex.
use eth2030_ethrex::genesis;
use ethrex::initializers::init_store;
use ethrex_blockchain::{
    Blockchain, BlockchainOptions,
    payload::{BuildPayloadArgs, create_payload},
};
use ethrex_common::{Address, H256, types::Fork};
use ethrex_vm::{orbit, system_contracts::system_contracts_for_fork};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn same_chain_id_does_not_activate_orbit() -> eyre::Result<()> {
    let mut g = genesis(31580, 1770000000, H256::repeat_byte(0x22))?;
    g.alloc.retain(|address, _| {
        system_contracts_for_fork(Fork::Amsterdam).any(|c| c.address == *address)
    });
    assert!(orbit::active(g.config.chain_id.into(), Fork::Amsterdam).is_none());
    assert!(orbit::manifest(g.config.chain_id).is_none());
    let args = BuildPayloadArgs {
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
    };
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
