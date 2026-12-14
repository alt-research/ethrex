//! Private ETH2030 Orbit D04 execution profile. No signing keys are needed by the EL.
use ethrex_common::{
    Address, H256, U256,
    constants::MAINNET_DEPOSIT_CONTRACT_ADDRESS,
    types::{Fork, Genesis, GenesisAccount},
};
use ethrex_vm::{
    orbit::{self, QUEUES, VERIFIER},
    system_contracts::system_contracts_for_fork,
};
use eyre::{Result, ensure};
use lean_pq::xmss;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const QUEUE_ARTIFACT: &[u8] = include_bytes!("../contracts/runtimes023.json");
const DEPOSIT_ARTIFACT: &[u8] = include_bytes!("../contracts/deposit.json");
const LOCK: &str = "faa205198b8c7e80a02ba159429ce91679c19f5f28cadaf9f5f1b3c905bd4043";
const CL: &str = "fcf6be6872e91266d3b3d73228f8ffb652668c17";
const SDK: &str = "c61a17c4349fc810cb3715cf6d7ae71a871da365";

pub fn verify(input: &[u8]) -> bool {
    if input.len() != 1966 {
        return false;
    }
    let Ok(key) = xmss::PublicKey::from_bytes(&input[..36]) else {
        return false;
    };
    let Ok(message) = input[36..72].try_into() else {
        return false;
    };
    let Ok(signature) = xmss::Signature::from_bytes(&input[72..]) else {
        return false;
    };
    key.verify(message, &signature).is_ok()
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
struct Proof {
    mode: String,
}
#[derive(Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
struct Requests {
    profile: String,
    contract_lock: String,
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    schema: String,
    lineage: String,
    consensus_revision: String,
    crypto_revision: String,
    chain_id: u64,
    genesis_time: u64,
    genesis_validators_root: String,
    execution_genesis_hash: String,
    preset: String,
    slots_per_epoch: u64,
    slot_duration_ms: u64,
    core_size: u64,
    orbit_size: u64,
    activation_mode: String,
    preparation_version: String,
    fork_version: String,
    fork_epoch: u64,
    el_timestamp: u64,
    execution_proof: Proof,
    execution_requests: Requests,
}

impl Manifest {
    pub fn new(g: &Genesis, root: H256, core: u64, orbit: u64) -> Self {
        Self::d04(
            g.config.chain_id,
            g.timestamp,
            root,
            g.get_block().hash(),
            core,
            orbit,
        )
    }

    fn d04(
        chain_id: u64,
        genesis_time: u64,
        root: H256,
        hash: H256,
        core_size: u64,
        orbit_size: u64,
    ) -> Self {
        Self {
            schema: "eth2030-orbit-manifest-v2".into(),
            lineage: "orbit-fcf6be68-xmss023-v1".into(),
            consensus_revision: CL.into(),
            crypto_revision: SDK.into(),
            chain_id,
            genesis_time,
            genesis_validators_root: format!("{root:#x}"),
            execution_genesis_hash: format!("{hash:#x}"),
            preset: "minimal".into(),
            slots_per_epoch: 8,
            slot_duration_ms: 6000,
            core_size,
            orbit_size,
            activation_mode: "genesis".into(),
            preparation_version: "0x00000000".into(),
            fork_version: "0x85580001".into(),
            fork_epoch: 0,
            el_timestamp: genesis_time,
            execution_proof: Proof {
                mode: "disabled".into(),
            },
            execution_requests: Requests {
                profile: "orbit-fcf6be68-sdk023-requests-v1".into(),
                contract_lock: LOCK.into(),
            },
        }
    }

    pub fn identity(&self) -> Result<Vec<u8>> {
        let root: H256 = self.genesis_validators_root.parse()?;
        let hash: H256 = self.execution_genesis_hash.parse()?;
        ensure!(
            !root.is_zero()
                && !hash.is_zero()
                && self.chain_id != 0
                && (1..=u64::MAX / 1000).contains(&self.genesis_time),
            "invalid network identity"
        );
        ensure!(
            (1..=16384).contains(&self.core_size) && self.orbit_size <= 16384 - self.core_size,
            "invalid attesting capacity"
        );
        ensure!(
            *self
                == Self::d04(
                    self.chain_id,
                    self.genesis_time,
                    root,
                    hash,
                    self.core_size,
                    self.orbit_size
                ),
            "unsupported D04 profile or noncanonical identity"
        );
        let mut out = b"eth2030/orbit-manifest/v1\0".to_vec();
        out.extend(hex::decode(CL)?);
        out.extend(hex::decode(SDK)?);
        out.extend(root.as_bytes());
        out.extend(hash.as_bytes());
        for n in [
            self.chain_id,
            self.genesis_time,
            self.slots_per_epoch,
            self.slot_duration_ms,
            self.core_size,
            self.orbit_size,
            self.fork_epoch,
            self.el_timestamp,
        ] {
            out.extend(n.to_le_bytes());
        }
        out.extend([0, 0]); // minimal, genesis
        out.extend(hex::decode(&self.preparation_version[2..])?);
        out.extend(hex::decode(&self.fork_version[2..])?);
        out.push(0); // proof disabled
        out.extend(b"orbit-requests-v1\0");
        out.extend(hex::decode(LOCK)?);
        Ok(out)
    }

    pub fn validate(&self, g: &Genesis) -> Result<String> {
        let id = hex::encode(Sha256::digest(self.identity()?));
        let root = self.genesis_validators_root.parse()?;
        ensure!(
            *self == Self::new(g, root, self.core_size, self.orbit_size),
            "EL genesis mismatch"
        );
        // The genesis block hash does not cover ChainConfig. Check the fork schedule
        // separately and pin the upstream Amsterdam predeploys as well as D04.
        let template = genesis(self.chain_id, self.genesis_time, root)?;
        ensure!(
            g.config == template.config,
            "unsupported D04 chain configuration"
        );
        ensure!(!g.alloc.contains_key(&VERIFIER), "reserved XMSS precompile");
        for (address, expected) in template.alloc {
            ensure!(
                g.alloc.get(&address) == Some(&expected),
                "unexpected runtime, nonce, balance or storage at {address:#x}"
            );
        }
        Ok(id)
    }

    pub fn activate(&self, g: &Genesis) -> Result<String> {
        let id = self.validate(g)?;
        orbit::install(orbit::Profile {
            chain_id: self.chain_id,
            manifest_json: serde_json::to_string(self)?,
            verify,
        })
        .map_err(|_| eyre::eyre!("Orbit already active"))?;
        Ok(id)
    }
}

fn contracts(root: H256) -> Result<BTreeMap<Address, GenesisAccount>> {
    let lock = Sha256::new()
        .chain_update(QUEUE_ARTIFACT)
        .chain_update(DEPOSIT_ARTIFACT)
        .finalize();
    ensure!(hex::encode(lock) == LOCK, "contract bundle mismatch");
    let queues: serde_json::Value = serde_json::from_slice(QUEUE_ARTIFACT)?;
    let deposit: serde_json::Value = serde_json::from_slice(DEPOSIT_ARTIFACT)?;
    let account = |v: &serde_json::Value, storage| -> Result<GenesisAccount> {
        let code = hex::decode(
            v["runtime"]
                .as_str()
                .ok_or_else(|| eyre::eyre!("missing runtime"))?,
        )?;
        Ok(GenesisAccount {
            code: code.into(),
            storage,
            balance: U256::zero(),
            nonce: 1,
        })
    };
    let mut alloc = BTreeMap::new();
    for q in QUEUES {
        let storage = BTreeMap::from([(U256::from(4), U256::from_big_endian(root.as_bytes()))]);
        alloc.insert(q.address(), account(&queues["contracts"][q.name], storage)?);
    }
    let mut storage = BTreeMap::new();
    let mut previous = [0_u8; 32];
    for h in 1..32 {
        previous = Sha256::new()
            .chain_update(previous)
            .chain_update(previous)
            .finalize()
            .into();
        storage.insert(U256::from(33 + h), U256::from_big_endian(&previous));
    }
    alloc.insert(
        MAINNET_DEPOSIT_CONTRACT_ADDRESS,
        account(&deposit, storage)?,
    );
    Ok(alloc)
}

pub fn genesis(chain_id: u64, timestamp: u64, root: H256) -> Result<Genesis> {
    let mut g: Genesis = serde_json::from_str(include_str!("../../fixtures/genesis/l1-bal.json"))?;
    // D04 freezes Amsterdam. Later predeploys must not change its genesis root.
    let predeploys: Vec<_> = system_contracts_for_fork(Fork::Amsterdam)
        .map(|contract| contract.address)
        .collect();
    g.alloc.retain(|address, _| predeploys.contains(address));
    g.alloc.extend(contracts(root)?);
    ensure!(
        g.alloc.len() == predeploys.len() + QUEUES.len(),
        "incomplete Amsterdam predeploy set"
    );
    g.config.chain_id = chain_id;
    g.timestamp = timestamp;
    g.difficulty = U256::zero();
    g.nonce = 0;
    g.gas_limit = 30_000_000;
    g.slot_number = Some(0);
    Ok(g)
}
