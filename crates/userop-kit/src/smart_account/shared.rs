use alloy::primitives::{Address, Bytes, U256, aliases::U192};
use alloy_sol_types::SolCall;

use crate::{
    abis::{
        base_account::BaseAccount, entry_point::EntryPoint,
        simple_account_factory::SimpleAccountFactory,
    },
    provider::ChainReader,
    smart_account::{Call, SmartAccountError},
};

const DELEGATION_PREFIX: [u8; 3] = [0xef, 0x01, 0x00];

/// Reads `sender`'s key-0 nonce from `entry_point`.
pub async fn entry_point_nonce(
    provider: &dyn ChainReader,
    entry_point: Address,
    sender: Address,
) -> Result<U256, SmartAccountError> {
    let calldata = EntryPoint::getNonceCall::new((sender, U192::ZERO)).abi_encode();
    let ret = provider.call(entry_point, &calldata).await?;

    let nonce = EntryPoint::getNonceCall::abi_decode_returns(&ret)?;

    Ok(nonce)
}

/// Resolves the address of a SimpleAccount deployed through a factory.
pub async fn resolve_address(
    provider: &dyn ChainReader,
    factory: Address,
    owner: Address,
    salt: U256,
) -> Result<Address, SmartAccountError> {
    let calldata = SimpleAccountFactory::getAddressCall::new((owner, salt)).abi_encode();
    let ret = provider.call(factory, &calldata).await?;
    let address = SimpleAccountFactory::getAddressCall::abi_decode_returns(&ret)?;

    Ok(address)
}

/// Encodes `calls` as `executeBatch(Call[])`, or empty calldata when there are none.
pub fn encode_execute_batch(calls: &[Call]) -> Bytes {
    if calls.is_empty() {
        // If no calls, return empty data to save gas.
        return Bytes::new();
    }

    let calls = calls
        .iter()
        .map(|call| BaseAccount::Call {
            target: call.to,
            value: call.value,
            data: call.data.clone(),
        })
        .collect();

    BaseAccount::executeBatchCall::new((calls,))
        .abi_encode()
        .into()
}

/// Returns the EOA `account`'s authorization address.
///
/// Returns None if `account` is not 7702-delegated.
pub async fn account_authorization(
    provider: &dyn ChainReader,
    address: Address,
) -> Result<Option<Address>, SmartAccountError> {
    let code = provider.get_code_at(address).await?;

    if code.len() == DELEGATION_PREFIX.len() + Address::len_bytes()
        && code.starts_with(&DELEGATION_PREFIX)
    {
        Ok(Some(Address::from_slice(&code[DELEGATION_PREFIX.len()..])))
    } else {
        Ok(None)
    }
}
