//! The private ETH2030 D04 profile is installed once at node startup, before node services
//! start. The ordinary Ethrex binary never installs a verifier.
use ethrex_common::{Address, H160, U256, types::Fork};
use std::sync::OnceLock;

pub const VERIFIER: Address = H160([
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x85, 0xa4,
]);
pub const VERIFY_GAS: u64 = 150_000;

pub struct Profile {
    pub chain_id: u64,
    pub manifest_json: String,
    pub verify: fn(&[u8]) -> bool,
}

static PROFILE: OnceLock<Profile> = OnceLock::new();

pub(crate) fn installed() -> Option<&'static Profile> {
    PROFILE.get()
}

pub fn manifest(chain_id: u64) -> Option<&'static str> {
    PROFILE
        .get()
        .filter(|p| p.chain_id == chain_id)
        .map(|p| p.manifest_json.as_str())
}

pub fn install(profile: Profile) -> Result<(), Profile> {
    PROFILE.set(profile)
}

#[inline]
pub fn active(chain_id: U256, fork: Fork) -> Option<&'static Profile> {
    PROFILE
        .get()
        .filter(|p| U256::from(p.chain_id) == chain_id && fork == Fork::Amsterdam)
}

#[derive(Debug, Clone, Copy)]
pub struct Queue {
    pub name: &'static str,
    pub tag: u8,
    pub width: usize,
    pub capacity: usize,
}

impl Queue {
    pub fn address(self) -> Address {
        Address::from_low_u64_be(0x85b0 + u64::from(self.tag))
    }
    pub fn valid_length(self, len: usize) -> bool {
        len.is_multiple_of(self.width) && len / self.width <= self.capacity
    }
}

// Ascending EIP-7685 type order, after the Amsterdam requests.
pub const QUEUES: [Queue; 3] = [
    Queue {
        name: "validator",
        tag: 7,
        width: 104,
        capacity: 64,
    },
    Queue {
        name: "builder",
        tag: 8,
        width: 68,
        capacity: 4,
    },
    Queue {
        name: "exit",
        tag: 9,
        width: 36,
        capacity: 16,
    },
];
