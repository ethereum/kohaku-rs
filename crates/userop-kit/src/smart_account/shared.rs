use alloy::primitives::{Address, Bytes, U256, aliases::U192};
use alloy_sol_types::SolCall;

use crate::{
    abis::{
        base_account::BaseAccount, entry_point::EntryPoint,
        simple_account_factory::SimpleAccountFactory,
    },
    provider::Provider,
    smart_account::{Call, SmartAccountError},
};

const DELEGATION_PREFIX: [u8; 3] = [0xef, 0x01, 0x00];

/// Reads `sender`'s key-0 nonce from `entry_point`.
pub async fn entry_point_nonce<P: Provider>(
    provider: &P,
    entry_point: Address,
    sender: Address,
) -> Result<U256, SmartAccountError> {
    let calldata = EntryPoint::getNonceCall::new((sender, U192::ZERO)).abi_encode();
    let ret = provider
        .call(entry_point, &calldata)
        .await
        .map_err(SmartAccountError::Other)?;

    let nonce =
        EntryPoint::getNonceCall::abi_decode_returns(&ret).map_err(SmartAccountError::other)?;

    Ok(nonce)
}

/// Resolves the address of a SimpleAccount deployed through a factory.
pub async fn resolve_address<P: Provider>(
    provider: &P,
    factory: Address,
    owner: Address,
    salt: U256,
) -> Result<Address, SmartAccountError> {
    let calldata = SimpleAccountFactory::createAccountCall::new((owner, salt)).abi_encode();
    let ret = provider
        .call(factory, &calldata)
        .await
        .map_err(SmartAccountError::Other)?;
    let address = SimpleAccountFactory::createAccountCall::abi_decode_returns(&ret)
        .map_err(SmartAccountError::other)?;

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
pub async fn account_authorization<P: Provider>(
    provider: &P,
    address: Address,
) -> Result<Option<Address>, SmartAccountError> {
    let code = provider
        .get_code_at(address)
        .await
        .map_err(SmartAccountError::Other)?;

    if code.len() == DELEGATION_PREFIX.len() + Address::len_bytes()
        && code.starts_with(&DELEGATION_PREFIX)
    {
        Ok(Some(Address::from_slice(&code[DELEGATION_PREFIX.len()..])))
    } else {
        Ok(None)
    }
}
