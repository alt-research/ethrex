#[path = "d04/engine.rs"]
mod engine;
use eth2030_ethrex::{Manifest, genesis, verify};
use ethrex::initializers::init_store;
use ethrex_blockchain::{
    Blockchain, BlockchainOptions,
    payload::{BuildPayloadArgs, create_payload},
};
use ethrex_common::{
    Address, H256, U256,
    types::{EIP1559Transaction, Fork, GenesisAccount, Transaction, TxKind},
    utils::keccak,
};
use ethrex_rlp::encode::PayloadRLPEncode;
use ethrex_vm::orbit::{self, QUEUES};
use k256::ecdsa::SigningKey;
use serde_json::Value;
use sha2::{Digest, Sha256};

fn cases() -> Vec<Value> {
    serde_json::from_str::<Value>(include_str!("public-sdk023.json")).unwrap()["cases"]
        .as_array()
        .unwrap()
        .clone()
}

fn bytes(case: &Value, key: &str) -> Vec<u8> {
    hex::decode(case[key].as_str().unwrap()).unwrap()
}

#[test]
fn manifest_corpus() {
    let fixtures: Value = serde_json::from_str(include_str!("manifest-cases.json")).unwrap();
    for c in fixtures["cases"].as_array().unwrap() {
        let identity = serde_json::from_str::<Manifest>(c["json"].as_str().unwrap())
            .ok()
            .and_then(|m| m.identity().ok());
        assert_eq!(identity.is_some(), c["valid"], "{}", c["name"]);
        if let Some(id) = identity {
            assert_eq!(hex::encode(&id), c["identity_hex"]);
            assert_eq!(hex::encode(Sha256::digest(id)), c["identity_sha256"]);
        }
    }
}

#[test]
fn sdk023_vectors() {
    for c in cases() {
        let mut input = [
            bytes(&c, "public_key"),
            bytes(&c, "message"),
            bytes(&c, "signature"),
        ]
        .concat();
        assert!(verify(&input));
        assert!(!verify(&input[1..]));
        for i in [0, 36, 72, 1965] {
            input[i] ^= 1;
            assert!(!verify(&input));
            input[i] ^= 1;
        }
    }
}

#[test]
fn amsterdam_genesis_stays_identical_across_upstream_forks() {
    // Fixed input and outputs from the pre-Hegota ETH2030 binary at 948984e1.
    let root = H256::repeat_byte(0x22);
    let g = genesis(31580, 1770000000, root).unwrap();
    assert_eq!(
        format!("{:#x}", g.get_block().hash()),
        "0xbea7626f22f6ff7ca6e71583129531c7b8d9ace3064ca768f9098cbd91fc8f13"
    );
    assert_eq!(
        Manifest::new(&g, root, 12, 4).validate(&g).unwrap(),
        "df6bdfdc70af60952ee0b9df323ee3e9c882388be0e4c35c274d6f45dd6583b1"
    );
}

#[test]
fn reject_mismatched_and_rehashed_genesis() {
    let root = H256::repeat_byte(0x22);
    let mut g = genesis(31580, 1770000000, root).unwrap();
    let m = Manifest::new(&g, root, 12, 4);
    m.validate(&g).unwrap();
    let mut changed_schedule = g.clone();
    changed_schedule.config.hegota_time = Some(g.timestamp + 100);
    assert_eq!(changed_schedule.get_block().hash(), g.get_block().hash());
    assert!(m.validate(&changed_schedule).is_err());
    g.config.chain_id += 1;
    assert!(m.validate(&g).is_err());
    g.alloc
        .get_mut(&QUEUES[0].address())
        .unwrap()
        .storage
        .clear();
    assert!(Manifest::new(&g, root, 12, 4).validate(&g).is_err());
    for q in QUEUES {
        assert!(q.valid_length(q.capacity * q.width));
        assert!(!q.valid_length((q.capacity + 1) * q.width));
        assert!(!q.valid_length(q.width - 1));
    }
}

fn signed(key: &SigningKey, to: Address, nonce: u64, data: Vec<u8>) -> Transaction {
    let value = if to == ethrex_common::constants::MAINNET_DEPOSIT_CONTRACT_ADDRESS {
        U256::from(1_000_000_000_000_000_000u64)
    } else {
        U256::one()
    };
    let tx = EIP1559Transaction {
        chain_id: 31580,
        nonce,
        max_priority_fee_per_gas: 1,
        max_fee_per_gas: 10_000_000_000,
        gas_limit: 1_000_000,
        to: TxKind::Call(to),
        value,
        data: data.into(),
        ..Default::default()
    };
    let mut buf = vec![2];
    tx.encode_payload(&mut buf);
    let (sig, rid) = key.sign_prehash_recoverable(&keccak(&buf).0).unwrap();
    let raw = sig.to_bytes();
    Transaction::EIP1559Transaction(EIP1559Transaction {
        signature_r: U256::from_big_endian(&raw[..32]),
        signature_s: U256::from_big_endian(&raw[32..]),
        signature_y_parity: rid.to_byte().into(),
        ..tx
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn build_import_drain() -> eyre::Result<()> {
    let key = SigningKey::from_bytes(&[1u8; 32].into())?;
    let sender = Address::from_slice(
        &keccak(&key.verifying_key().to_encoded_point(false).as_bytes()[1..]).0[12..],
    );
    let root = H256::repeat_byte(0x22);
    let mut g = genesis(31580, 1770000000, root)?;
    g.alloc.insert(
        sender,
        GenesisAccount {
            nonce: 0,
            balance: U256::from(2_000_000_000_000_000_000u64),
            code: Default::default(),
            storage: Default::default(),
        },
    );
    Manifest::new(&g, root, 12, 4).activate(&g)?;
    assert!(orbit::active(1.into(), Fork::Amsterdam).is_none());
    assert!(orbit::active(31580.into(), Fork::Osaka).is_none());
    assert!(orbit::active(31580.into(), Fork::Hegota).is_none());
    let store = init_store("memory", g.clone()).await?;
    let builder = Blockchain::new(store.clone(), BlockchainOptions::default());
    let other = init_store("memory", g.clone()).await?;
    let importer = Blockchain::new(other.clone(), BlockchainOptions::default());
    let mut args = BuildPayloadArgs {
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
    let (calldata, deposit_request) = deposit();
    let mut txs = vec![signed(&key, g.config.deposit_contract_address, 0, calldata)];
    let mut commitment = Sha256::new();
    commitment.update(Sha256::digest(&deposit_request));
    let mut expected = vec![deposit_request];
    for (c, q) in cases().iter().zip(QUEUES) {
        let record = bytes(c, "record");
        assert_eq!(record.len(), q.width);
        let mut input = [record.clone(), bytes(c, "signature")].concat();
        txs.push(signed(&key, q.address(), txs.len() as u64, input.clone()));
        input[1] ^= 1;
        txs.push(signed(&key, q.address(), txs.len() as u64, input));
        let req = [vec![q.tag], record].concat();
        commitment.update(Sha256::digest(&req));
        expected.push(req);
    }
    let result = builder
        .build_payload_with_transactions(create_payload(&args, &store, Default::default())?, txs)?;
    assert_eq!(
        result
            .receipts
            .iter()
            .map(|r| r.succeeded)
            .collect::<Vec<_>>(),
        [true, true, false, true, false, true, false]
    );
    let requests = result
        .requests
        .iter()
        .filter(|r| !r.is_empty())
        .map(|r| r.0.to_vec())
        .collect::<Vec<_>>();
    assert_eq!(requests, expected);
    assert_eq!(
        result.payload.header.requests_hash,
        Some(H256::from_slice(&commitment.finalize()))
    );
    let mut forged = result.payload.clone();
    forged.header.requests_hash = Some(H256::from_slice(&Sha256::digest([])));
    assert!(
        importer
            .add_block_pipeline(forged, result.block_access_list.clone().map(Into::into))
            .is_err()
    );
    args.parent = result.payload.hash();
    args.timestamp += 6;
    args.slot_number = Some(2);
    importer.add_block_pipeline(result.payload, result.block_access_list.map(Into::into))?;
    let next = importer.build_payload_with_transactions(
        create_payload(&args, &other, Default::default())?,
        vec![],
    )?;
    assert!(next.requests.iter().all(|r| r.is_empty()));
    assert_eq!(
        next.payload.header.requests_hash,
        Some(H256::from_slice(&Sha256::digest([])))
    );
    // Five separate admissions of the public builder fixture span two blocks.
    // The CL owns deduplication. The EL must preserve all paid records in order.
    let c = &cases()[1];
    let q = QUEUES[1];
    let record = bytes(c, "record");
    let data = [record.clone(), bytes(c, "signature")].concat();
    let txs = (7..12)
        .map(|nonce| signed(&key, q.address(), nonce, data.clone()))
        .collect();
    let batch = importer
        .build_payload_with_transactions(create_payload(&args, &other, Default::default())?, txs)?;
    assert!(batch.receipts.iter().all(|r| r.succeeded));
    let builder_bytes = |requests: &[ethrex_common::types::requests::EncodedRequests]| {
        requests
            .iter()
            .filter(|r| !r.is_empty())
            .flat_map(|r| r.0.to_vec())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        builder_bytes(&batch.requests),
        [vec![8], record.repeat(4)].concat()
    );
    args.parent = batch.payload.hash();
    args.slot_number = Some(3);
    args.timestamp += 6;
    importer.add_block_pipeline(batch.payload, batch.block_access_list.map(Into::into))?;
    let rest = importer.build_payload_with_transactions(
        create_payload(&args, &other, Default::default())?,
        vec![],
    )?;
    assert_eq!(builder_bytes(&rest.requests), [vec![8], record].concat());
    Ok(())
}

// The private profile reuses the canonical deposit event. Independently produce
// the ABI encoding, SSZ DepositData root and expected EIP-6110 wire record.
fn deposit() -> (Vec<u8>, Vec<u8>) {
    let record = bytes(&cases()[0], "record");
    let pk = [vec![0; 12], record[..36].to_vec()].concat();
    let wc = record[36..68].to_vec();
    let sig = [record[68..].to_vec(), vec![0; 60]].concat();
    let amount = 1_000_000_000u64.to_le_bytes();
    let hash = |a: &[u8], b: &[u8]| -> Vec<u8> {
        Sha256::new()
            .chain_update(a)
            .chain_update(b)
            .finalize()
            .to_vec()
    };
    let pk_root = hash(&pk, &[0; 16]);
    let sig_root = hash(&hash(&sig[..64], &[]), &hash(&sig[64..], &[0; 32]));
    let root = hash(
        &hash(&pk_root, &wc),
        &hash(&[amount.as_slice(), &[0; 24]].concat(), &sig_root),
    );
    let mut input = keccak(b"deposit(bytes,bytes,bytes,bytes32)").0[..4].to_vec();
    for n in [128, 224, 288] {
        input.extend(U256::from(n).to_big_endian());
    }
    input.extend(root);
    for field in [&pk, &wc, &sig] {
        input.extend(U256::from(field.len()).to_big_endian());
        input.extend(field);
        input.resize(
            input.len() + field.len().next_multiple_of(32) - field.len(),
            0,
        );
    }
    (
        input,
        [vec![0], pk, wc, amount.to_vec(), sig, vec![0; 8]].concat(),
    )
}
