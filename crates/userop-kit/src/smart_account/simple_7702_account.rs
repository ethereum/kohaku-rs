//! EIP-7702 accounts using the Simple7702 execution ABI.

use std::sync::Arc;

use alloy::{
    primitives::{Address, Bytes, U256, address},
    rpc::types::Authorization,
};

use crate::{
    entry_point::ENTRY_POINT_08,
    provider::ChainReader,
    smart_account::{
        AccountInit, Call, ECDSA_STUB_SIGNATURE, SmartAccount, SmartAccountError,
        shared::{account_authorization, encode_execute_batch, entry_point_nonce},
    },
};

/// The eth-infinitism Simple7702Account v0.8 implementation address.
///
/// This is a deterministic deployment address. It is not deployed on every chain.
pub const SIMPLE_7702_ACCOUNT_IMPLEMENTATION_V08: Address =
    address!("0xe6Cae83BdE06E4c305530e199D7217f42808555B");

/// An EIP-7702 account using the Simple7702 execution ABI.
#[derive(Clone)]
pub struct Simple7702Account {
    owner: Address,
    chain_id: u64,
    reader: Arc<dyn ChainReader>,
    implementation: Address,
    redelegate: bool,
}

impl Simple7702Account {
    /// Creates an account that delegates `owner` to `implementation`.
    ///
    /// The implementation must support Simple7702Account's v0.8 EIP-712
    /// signature validation and atomic execution ABI.
    pub fn new(
        reader: impl ChainReader + 'static,
        owner: Address,
        implementation: Address,
        chain_id: u64,
    ) -> Self {
        Self {
            owner,
            chain_id,
            reader: Arc::new(reader),
            implementation,
            redelegate: false,
        }
    }

    /// Allows [`SmartAccount::init`] to replace a delegation to another
    /// implementation.
    ///
    /// Without it, `init` returns [`SmartAccountError::AlreadyDelegated`] if
    /// `owner` is delegated to an implementation other than `implementation`.
    #[must_use]
    pub fn redelegate(mut self) -> Self {
        self.redelegate = true;
        self
    }

    /// The authorization for a transaction the owner sends itself.
    ///
    /// Returns `None` if already delegated.
    pub async fn self_authorization(&self) -> Result<Option<Authorization>, SmartAccountError> {
        self.authorization(1).await
    }

    async fn authorization(
        &self,
        nonce_offset: u64,
    ) -> Result<Option<Authorization>, SmartAccountError> {
        match account_authorization(&*self.reader, self.owner).await? {
            Some(current) if current == self.implementation => return Ok(None),
            Some(current) if !self.redelegate => {
                return Err(SmartAccountError::AlreadyDelegated(current));
            }
            _ => {}
        }
        let nonce = self.reader.get_transaction_count(self.owner).await? + nonce_offset;

        Ok(Some(Authorization {
            chain_id: U256::from(self.chain_id),
            address: self.implementation,
            nonce,
        }))
    }
}

#[cfg_attr(native, async_trait::async_trait)]
#[cfg_attr(wasm, async_trait::async_trait(?Send))]
impl SmartAccount for Simple7702Account {
    fn entry_point(&self) -> Address {
        ENTRY_POINT_08
    }

    fn chain_id(&self) -> u64 {
        self.chain_id
    }

    fn address(&self) -> Address {
        self.owner
    }

    async fn nonce(&self) -> Result<U256, SmartAccountError> {
        entry_point_nonce(&*self.reader, ENTRY_POINT_08, self.owner).await
    }

    async fn init(&self) -> Result<AccountInit, SmartAccountError> {
        Ok(self
            .authorization(0)
            .await?
            .map_or(AccountInit::None, AccountInit::Eip7702))
    }

    fn stub_signature(&self) -> Bytes {
        ECDSA_STUB_SIGNATURE.clone()
    }

    fn encode_calls(&self, calls: &[Call]) -> Bytes {
        encode_execute_batch(calls)
    }
}

#[cfg(all(test, native))]
mod tests {
    use alloy::{providers::ProviderBuilder, transports::mock::Asserter};

    use super::*;

    fn delegation_code(implementation: Address) -> Bytes {
        [&[0xef, 0x01, 0x00], implementation.as_slice()]
            .concat()
            .into()
    }

    #[tokio::test]
    async fn init_uses_selected_implementation_and_current_native_nonce() {
        let mock = Asserter::new();
        let provider = ProviderBuilder::new().connect_mocked_client(mock.clone());
        let implementation = Address::repeat_byte(0x77);
        let account =
            Simple7702Account::new(provider, Address::repeat_byte(0x44), implementation, 1);
        mock.push_success(&Bytes::new());
        mock.push_success(&"0x9");

        let AccountInit::Eip7702(auth) = account.init().await.unwrap() else {
            panic!("Expected EIP-7702 delegation");
        };

        assert_eq!(auth.address, implementation);
        assert_eq!(auth.nonce, 9);
    }

    #[tokio::test]
    async fn init_already_delegated() {
        let mock = Asserter::new();
        let provider = ProviderBuilder::new().connect_mocked_client(mock.clone());
        let implementation = Address::repeat_byte(0x77);
        let account =
            Simple7702Account::new(provider, Address::repeat_byte(0x44), implementation, 1);

        mock.push_success(&delegation_code(implementation));

        let init = account.init().await.unwrap();

        assert!(matches!(init, AccountInit::None));
    }

    #[tokio::test]
    async fn init_rejects_delegation_to_another_implementation() {
        let mock = Asserter::new();
        let provider = ProviderBuilder::new().connect_mocked_client(mock.clone());
        let other = Address::repeat_byte(0x88);
        let account = Simple7702Account::new(
            provider,
            Address::repeat_byte(0x44),
            Address::repeat_byte(0x77),
            1,
        );
        mock.push_success(&delegation_code(other));

        let error = account.init().await.unwrap_err();

        assert!(matches!(error, SmartAccountError::AlreadyDelegated(address) if address == other));
    }

    #[tokio::test]
    async fn redelegate_replaces_delegation_to_another_implementation() {
        let mock = Asserter::new();
        let provider = ProviderBuilder::new().connect_mocked_client(mock.clone());
        let implementation = Address::repeat_byte(0x77);
        let account =
            Simple7702Account::new(provider, Address::repeat_byte(0x44), implementation, 1)
                .redelegate();
        mock.push_success(&delegation_code(Address::repeat_byte(0x88)));
        mock.push_success(&"0x9");

        let AccountInit::Eip7702(auth) = account.init().await.unwrap() else {
            panic!("Expected EIP-7702 delegation");
        };

        assert_eq!(auth.address, implementation);
    }
}
