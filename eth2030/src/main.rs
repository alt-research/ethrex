use clap::{CommandFactory, FromArgMatches, Parser};
use eth2030_ethrex::Manifest;
use ethrex::{
    cli::{CLI, Options},
    utils::is_memory_datadir,
};
use ethrex_common::types::Genesis;
use ethrex_config::networks::Network;
use eyre::{Result, ensure};
use std::{fs, path::PathBuf};

// Compile the upstream server runner with the product allocator and telemetry settings.
#[allow(dead_code, unexpected_cfgs)]
#[path = "../../cmd/ethrex/ethrex.rs"]
mod upstream;

#[derive(Parser)]
#[command(
    version,
    about = "ETH2030 experimental execution node for private Orbit D04 genesis"
)]
struct App {
    #[arg(long)]
    orbit_manifest: PathBuf,
    /// Verify the manifest, genesis and predeploys, then exit.
    #[arg(long)]
    check_orbit: bool,
    #[command(flatten)]
    opts: Options,
}

fn load(opts: &Options, m: &Manifest) -> Result<Genesis> {
    ensure!(
        !opts.dev && !opts.skip_genesis_validation,
        "Orbit requires genesis validation and an external consensus client"
    );
    let Some(network @ Network::GenesisPath(_)) = &opts.network else {
        eyre::bail!("provide --network with a private D04 genesis file")
    };
    let g = network.get_genesis()?;
    let id = m.validate(&g)?;
    println!(
        "D04 manifest {id} chain {} genesis {:#x}",
        g.config.chain_id,
        g.get_block().hash()
    );
    Ok(g)
}

fn main() -> Result<()> {
    // Snap sync cannot serve a private genesis forkchoice without peers.
    let matches = App::command()
        .mut_arg("syncmode", |a| {
            a.default_value("full")
                .long_help("Use full for fresh D04 networks.")
        })
        .get_matches();
    let App {
        orbit_manifest,
        check_orbit,
        opts,
    } = App::from_arg_matches(&matches)?;
    let m: Manifest = serde_json::from_slice(&fs::read(orbit_manifest)?)?;
    if check_orbit {
        load(&opts, &m)?;
        return Ok(());
    }
    upstream::run(
        CLI {
            opts,
            command: None,
        },
        move |opts| {
            let genesis = load(opts, &m)?;
            let id = m.activate(&genesis)?;
            if !is_memory_datadir(&opts.datadir) {
                opts.datadir = opts.datadir.join(format!("eth2030-d04-{id}"));
                opts.no_migrate = true;
            }
            Ok(Some(genesis))
        },
    )
}
