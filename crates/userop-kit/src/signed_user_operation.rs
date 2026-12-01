use alloy::{
    primitives::{Address, B256},
    sol_types::SolStruct,
};
use serde::{Deserialize, Serialize};

use crate::{
    entry_point::entry_point_domain,
    user_operation::{PackedUserOperation, UserOperation},
};

/// A signed 4337 UserOperation with an optional signed 7702 Authorization
/// ready to be sent to a bundler.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(js, derive(tsify::Tsify))]
#[cfg_attr(js, tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub struct SignedUserOperation {
    user_op: UserOperation,
    entry_point: Address,
    hash: B256,
}

impl SignedUserOperation {
    /// Wraps a signed `user_op` hashed under `entry_point`'s EIP-712 domain on `chain_id`.
    pub fn new(user_op: UserOperation, entry_point: Address, chain_id: u64) -> Self {
        let domain = entry_point_domain(entry_point, chain_id);
        let hash = PackedUserOperation::from(&user_op).eip712_signing_hash(&domain);

        Self {
            user_op,
            entry_point,
            hash,
        }
    }

    /// The hash for this `UserOperation`.
    #[must_use]
    pub fn hash(&self) -> B256 {
        self.hash
    }

    /// The EntryPoint for this `UserOperation`.
    #[must_use]
    pub fn entry_point(&self) -> Address {
        self.entry_point
    }

    /// The underlying `UserOperation`
    #[must_use]
    pub fn user_op(&self) -> &UserOperation {
        &self.user_op
    }
}
