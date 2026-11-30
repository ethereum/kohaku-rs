use alloy::{
    dyn_abi::Eip712Domain,
    primitives::{Address, B256},
    sol_types::SolStruct,
};
use serde::{Deserialize, Serialize};

use crate::user_operation::{PackedUserOperation, UserOperation};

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
    /// Wraps a signed `user_op` hashed under its EntryPoint's EIP-712 `domain`.
    pub fn new(user_op: UserOperation, entry_point: Address, domain: &Eip712Domain) -> Self {
        let hash = PackedUserOperation::from(&user_op).eip712_signing_hash(domain);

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
