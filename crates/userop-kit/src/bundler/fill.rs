use crate::{
    bundler::PrepareUserOperationError,
    signable_user_operation::SignableUserOperation,
    smart_account::{AccountInit, SmartAccount},
    user_operation::{Eip7702Auth, UserOperation},
    user_operation_request::UserOperationRequest,
};

/// Fills a `UserOperationRequest` from a `SmartAccount`, returning a `SignableUserOperation`.
pub async fn fill_user_operation<S: SmartAccount + ?Sized>(
    account: &S,
    request: UserOperationRequest<S::Call>,
) -> Result<SignableUserOperation, PrepareUserOperationError> {
    let nonce = account.nonce().await?;
    let (factory, factory_data, authorization) = match account.init().await? {
        AccountInit::None => (None, None, Eip7702Auth::None),
        AccountInit::Eip7702(auth) => (None, None, Eip7702Auth::Unsigned(auth)),
        AccountInit::Factory { factory, data } => (Some(factory), Some(data), Eip7702Auth::None),
    };
    let (paymaster, paymaster_data) = request.paymaster.unzip();

    let Some(max_fee_per_gas) = request.max_fee_per_gas else {
        return Err(PrepareUserOperationError::MissingMaxFeePerGas);
    };

    let Some(max_priority_fee_per_gas) = request.max_priority_fee_per_gas else {
        return Err(PrepareUserOperationError::MissingMaxPriorityFeePerGas);
    };

    let mut user_op = UserOperation {
        sender: account.address(),
        nonce,
        factory,
        factory_data,
        call_data: S::encode_calls(&request.calls),
        max_fee_per_gas,
        max_priority_fee_per_gas,
        paymaster,
        paymaster_data,
        authorization,
        signature: request
            .stub_signature
            .unwrap_or_else(|| account.stub_signature()),
        ..UserOperation::default()
    };
    if let Some(gas_limits) = request.gas_limits {
        user_op.set_gas_limits(gas_limits);
    }

    Ok(SignableUserOperation::new(
        user_op,
        account.entry_point(),
        account.chain_id(),
    ))
}

#[cfg(all(test, native))]
mod tests {
    use alloy::{
        primitives::{Address, Bytes, U256},
        providers::ProviderBuilder,
        sol_types::SolValue,
        transports::mock::Asserter,
    };

    use super::*;
    use crate::smart_account::SimpleAccount;

    #[tokio::test]
    async fn fills_entry_point_nonce() {
        let mock = Asserter::new();
        let provider = ProviderBuilder::new().connect_mocked_client(mock.clone());
        let address = Address::repeat_byte(0x99);
        let account = SimpleAccount::new(provider, address, 1);
        mock.push_success(&Bytes::from(U256::from(7).abi_encode()));

        let operation = fill_user_operation(&account, UserOperationRequest::default())
            .await
            .unwrap();

        assert_eq!(operation.user_op.nonce, U256::from(7));
        assert_eq!(operation.user_op.sender, address);
    }
}
