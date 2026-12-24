use alloy::primitives::{Address, Bytes, U256};
use kohaku_tornadocash::Call as CoreCall;

/// A contract call.
///
/// See [`kohaku_tornadocash::Call`] for more details.
#[derive(Debug, uniffi::Record)]
#[non_exhaustive]
pub struct Call {
    pub to: Address,
    pub data: Bytes,
    pub value: U256,
}

impl From<CoreCall> for Call {
    fn from(call: CoreCall) -> Self {
        Self {
            to: call.target,
            data: call.input,
            value: call.value,
        }
    }
}
