use std::borrow::Cow;

use alloy::{
    eips::eip1559::Eip1559Estimation,
    primitives::B256,
    providers::{Provider, RootProvider},
    rpc::types::state::StateOverride,
    transports::{TransportError, TransportResult},
};

use crate::{
    bundler::{PendingUserOperation, fill::fill_user_operation},
    signable_user_operation::SignableUserOperation,
    signed_user_operation::SignedUserOperation,
    smart_account::{SmartAccount, SmartAccountError},
    user_operation::{UserOperationGasLimits, UserOperationReceipt},
    user_operation_request::UserOperationRequest,
};

/// ERC-4337 bundler methods (ERC-7769).
///
/// Only available on providers connected to a bundler.
#[cfg_attr(native, async_trait::async_trait)]
#[cfg_attr(wasm, async_trait::async_trait(?Send))]
pub trait Bundler: Clone + Send + Sync {
    /// Root provider for the bundler endpoint's transport.
    fn root(&self) -> &RootProvider;

    /// Fees this bundler accepts for user operations.
    async fn get_user_operation_fees(&self) -> TransportResult<Eip1559Estimation>;

    /// Prepares a `UserOperationRequest` for signing.
    ///
    /// Attempts to fill in missing fields and estimate gas limits if they are not
    /// provided. Preparing with a generic `BundlerApi` will not fill missing gas
    /// fees because those are specific to the provider.
    async fn prepare_user_operation<S: SmartAccount>(
        &self,
        account: &S,
        mut request: UserOperationRequest<S::Call>,
    ) -> Result<SignableUserOperation, PrepareUserOperationError> {
        let estimate = request.gas_limits.is_none();
        let state_override = request.state_override.take();
        let mut op = fill_user_operation(account, request).await?;
        if estimate {
            let gas_limits = self
                .estimate_user_operation_gas(&op, state_override.as_ref())
                .await?;
            op.user_op.set_gas_limits(gas_limits);
        }

        Ok(op)
    }

    async fn estimate_user_operation_gas(
        &self,
        op: &SignableUserOperation,
        state_override: Option<&StateOverride>,
    ) -> TransportResult<UserOperationGasLimits> {
        //? The state override is an optional trailing param, so omit it rather
        //? than sending `null`.
        let Some(state_override) = state_override else {
            return self
                .root()
                .raw_request(
                    Cow::Borrowed("eth_estimateUserOperationGas"),
                    (op.user_op.clone(), op.entry_point()),
                )
                .await;
        };

        self.root()
            .raw_request(
                Cow::Borrowed("eth_estimateUserOperationGas"),
                (op.user_op.clone(), op.entry_point(), state_override.clone()),
            )
            .await
    }

    async fn send_user_operation(
        &self,
        op: &SignedUserOperation,
    ) -> TransportResult<PendingUserOperation> {
        let hash = self
            .root()
            .raw_request(
                Cow::Borrowed("eth_sendUserOperation"),
                (op.user_op(), op.entry_point()),
            )
            .await?;

        Ok(PendingUserOperation::new(self.root().clone(), hash))
    }

    async fn get_user_operation_receipt(
        &self,
        hash: B256,
    ) -> TransportResult<Option<UserOperationReceipt>> {
        self.root()
            .raw_request(Cow::Borrowed("eth_getUserOperationReceipt"), (hash,))
            .await
    }
}

/// A failure preparing a UserOperation.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PrepareUserOperationError {
    #[error("Smart account error: {0}")]
    SmartAccount(#[from] SmartAccountError),
    #[error("Transport error: {0}")]
    Transport(#[from] TransportError),
    #[error("Missing max_fee_per_gas")]
    MissingMaxFeePerGas,
    #[error("Missing max_priority_fee_per_gas")]
    MissingMaxPriorityFeePerGas,
}
