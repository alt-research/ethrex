//! Test-only bridge to the detached Lighthouse Orbit preparation and upgrade modules.
//! Runs in an isolated Cargo project built by hegota.py. No production keys or network.
use orbit_consensus::{Config, PROJECT_FORK_VERSION, heze_minimal as heze, minimal as pq};
use orbit_crypto::{
    SecretKey, VrfKey,
    authority::{Authority, LeafZero, Network, Role},
};
use ssz::{Decode, Encode};
use std::{env, fs, path::Path};
use tree_hash::TreeHash;
use zeroize::Zeroizing;

fn read<T: Decode>(name: &str) -> T {
    T::from_ssz_bytes(&fs::read(name).unwrap()).unwrap()
}

fn compare<T: Encode + TreeHash>(name: &str, value: &T) {
    let reference = fs::read(format!("{name}.ssz")).unwrap();
    assert!(reference == value.as_ssz_bytes(), "{name} SSZ mismatch");
    let root = fs::read(format!("{name}.root")).unwrap();
    assert_eq!(root, value.tree_hash_root().as_slice(), "{name} root");
}

fn seed() -> Zeroizing<[u8; 32]> {
    let mut bytes = Zeroizing::new([0; 32]);
    getrandom::fill(&mut *bytes).unwrap();
    bytes
}

fn generate() {
    let mut chain_id = [0; 32];
    chain_id[31] = 1;
    let genesis_validators_root = fs::read("genesis.root").unwrap().try_into().unwrap();
    let bls = fs::read("validators.bin").unwrap();
    assert_eq!(bls.len(), 24 * 48);
    for dir in ["work", "anchors"] {
        fs::create_dir(dir).unwrap();
    }
    for (i, key) in bls.chunks_exact(48).enumerate() {
        let signer = SecretKey::private_pruned(seed(), 0..=63).unwrap();
        let vrf = VrfKey::private_pruned(seed(), 0..=63).unwrap();
        let mut authority = Authority::enroll_fresh(
            Path::new("work"),
            Path::new("anchors"),
            &signer,
            Role::Validator,
            Network {
                chain_id,
                genesis_validators_root,
            },
            LeafZero::Registration,
        )
        .unwrap();
        let proof = authority.sign_registration(&signer, key).unwrap();
        assert_eq!(orbit_crypto::signature_leaf(&proof).unwrap(), 0);
        let data = [key, &signer.public_key(), &vrf.root(), &proof].concat();
        assert_eq!(data.len(), 2014);
        fs::write(format!("call-{i}.bin"), data).unwrap();
    }
}

fn process() {
    let mut state: heze::BeaconState = read("before.ssz");
    let requests = heze::ExecutionRequests {
        validator_pq_registrations: read("05.bin"),
        builder_pq_registrations: read("06.bin"),
        ..Default::default()
    };
    compare("requests", &requests);
    let initial = state.tree_hash_root();
    for request in &requests.validator_pq_registrations {
        let mut wrong = request.clone();
        wrong.source_address.0[0] ^= 1;
        heze::process_validator_pq_registration_request(&mut state, &wrong).unwrap();
    }
    for request in &requests.builder_pq_registrations {
        let mut wrong = request.clone();
        wrong.source_address.0[0] ^= 1;
        heze::process_builder_pq_registration_request(&mut state, &wrong).unwrap();
    }
    assert_eq!(initial, state.tree_hash_root(), "wrong source was admitted");
    for _ in 0..2 {
        for request in &requests.validator_pq_registrations {
            heze::process_validator_pq_registration_request(&mut state, request).unwrap();
        }
        for request in &requests.builder_pq_registrations {
            heze::process_builder_pq_registration_request(&mut state, request).unwrap();
        }
        compare("after", &state);
    }
}

fn main() {
    match env::args().nth(1).as_deref() {
        Some("generate") => generate(),
        Some("process") => process(),
        Some("upgrade") => {
            let pre: heze::BeaconState = read("pre.ssz");
            let config = Config {
                core_size: 12,
                orbit_size: 4,
            };
            let post = pq::upgrade(&pre, config, PROJECT_FORK_VERSION).unwrap();
            pq::validate_state(&post, config).unwrap();
            compare("post", &post);
        }
        _ => panic!("expected generate, process or upgrade"),
    }
}
