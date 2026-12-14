use clap::Parser;
use eth2030_ethrex::{Manifest, genesis};
use ethrex_common::{
    Address, H256, U256,
    types::{Genesis, GenesisAccount},
};
use std::{fs, path::PathBuf};

#[derive(Parser)]
#[command(about = "Create a new D04 EL genesis and matching manifest in a fresh directory")]
struct Args {
    #[arg(long)]
    output: PathBuf,
    #[arg(long)]
    genesis_time: u64,
    #[arg(long)]
    genesis_validators_root: H256,
    #[arg(long, default_value_t = 31580)]
    chain_id: u64,
    #[arg(long, default_value_t = 12)]
    core_size: u64,
    #[arg(long, default_value_t = 4)]
    orbit_size: u64,
    /// Fund one fresh local devnet account with 100 test ETH.
    #[arg(long)]
    fund: Option<Address>,
}
fn main() -> eyre::Result<()> {
    let args = Args::parse();
    let root = args.genesis_validators_root;
    let mut g = genesis(args.chain_id, args.genesis_time, root)?;
    if let Some(address) = args.fund {
        eyre::ensure!(
            !address.is_zero() && !g.alloc.contains_key(&address),
            "choose a fresh test account"
        );
        g.alloc.insert(
            address,
            GenesisAccount {
                nonce: 0,
                code: Default::default(),
                storage: Default::default(),
                balance: U256::from(100) * U256::exp10(18),
            },
        );
    }
    let m = Manifest::new(&g, root, args.core_size, args.orbit_size);
    let encoded = serde_json::to_vec_pretty(&g)?;
    let decoded: Genesis = serde_json::from_slice(&encoded)?;
    let id = m.validate(&decoded)?;
    fs::create_dir(&args.output)?;
    fs::write(args.output.join("genesis.json"), encoded)?;
    fs::write(
        args.output.join("orbit.json"),
        serde_json::to_vec_pretty(&m)?,
    )?;
    println!("D04 manifest {id} genesis {:#x}", g.get_block().hash());
    Ok(())
}
