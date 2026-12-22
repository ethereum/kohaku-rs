use std::sync::Arc;

use alloy::{
    primitives::{Address, Bytes},
    rpc::types::TransactionRequest,
};

pub type ProviderResult<T> = Result<T, ProviderError>;

/// A provider for userop-kit
#[cfg_attr(native, async_trait::async_trait)]
#[cfg_attr(wasm, async_trait::async_trait(?Send))]
pub trait Provider: Send + Sync {
    async fn get_code_at(&self, address: Address) -> ProviderResult<Bytes>;
    async fn get_transaction_count(&self, address: Address) -> ProviderResult<u64>;
    async fn call(&self, to: Address, data: &[u8]) -> ProviderResult<Bytes>;
}

#[derive(Clone)]
pub struct DynProvider(pub Arc<dyn Provider + 'static>);

#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct ProviderError(#[from] pub Box<dyn std::error::Error + Send + Sync>);

impl DynProvider {
    pub fn new(p: impl Provider + 'static) -> Self {
        DynProvider(Arc::new(p))
    }
}

#[cfg_attr(native, async_trait::async_trait)]
#[cfg_attr(wasm, async_trait::async_trait(?Send))]
impl Provider for DynProvider {
    async fn get_code_at(&self, address: Address) -> ProviderResult<Bytes> {
        self.0.get_code_at(address).await
    }

    async fn get_transaction_count(&self, address: Address) -> ProviderResult<u64> {
        self.0.get_transaction_count(address).await
    }

    async fn call(&self, to: Address, data: &[u8]) -> ProviderResult<Bytes> {
        self.0.call(to, data).await
    }
}

#[cfg_attr(native, async_trait::async_trait)]
#[cfg_attr(wasm, async_trait::async_trait(?Send))]
impl<P: alloy::providers::Provider> Provider for P {
    async fn get_code_at(&self, address: Address) -> ProviderResult<Bytes> {
        Ok(self
            .get_code_at(address)
            .await
            .map_err(|e| ProviderError(Box::new(e)))?)
    }

    async fn get_transaction_count(&self, address: Address) -> ProviderResult<u64> {
        Ok(self
            .get_transaction_count(address)
            .await
            .map_err(|e| ProviderError(Box::new(e)))?)
    }

    async fn call(&self, to: Address, data: &[u8]) -> ProviderResult<Bytes> {
        let request = TransactionRequest::default()
            .to(to)
            .input(data.to_vec().into());
        Ok(self
            .call(request)
            .await
            .map_err(|e| ProviderError(Box::new(e)))?)
    }
}

impl<P: alloy::providers::Provider + 'static> From<P> for DynProvider {
    fn from(provider: P) -> Self {
        DynProvider(Arc::new(provider))
    }
}
