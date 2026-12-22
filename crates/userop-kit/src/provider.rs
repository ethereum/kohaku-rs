use alloy::{
    primitives::{Address, Bytes},
    rpc::types::TransactionRequest,
};

pub type ReaderResult<T> = Result<T, ReaderError>;

/// A provider for userop-kit
#[cfg_attr(native, async_trait::async_trait)]
#[cfg_attr(wasm, async_trait::async_trait(?Send))]
pub trait ChainReader: Send + Sync {
    async fn get_code_at(&self, address: Address) -> ReaderResult<Bytes>;
    async fn get_transaction_count(&self, address: Address) -> ReaderResult<u64>;
    async fn call(&self, to: Address, data: &[u8]) -> ReaderResult<Bytes>;
}

#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct ReaderError(#[from] pub Box<dyn std::error::Error + Send + Sync>);

#[cfg_attr(native, async_trait::async_trait)]
#[cfg_attr(wasm, async_trait::async_trait(?Send))]
impl<P: alloy::providers::Provider> ChainReader for P {
    async fn get_code_at(&self, address: Address) -> ReaderResult<Bytes> {
        Ok(alloy::providers::Provider::get_code_at(self, address)
            .await
            .map_err(|e| ReaderError(Box::new(e)))?)
    }

    async fn get_transaction_count(&self, address: Address) -> ReaderResult<u64> {
        Ok(
            alloy::providers::Provider::get_transaction_count(self, address)
                .await
                .map_err(|e| ReaderError(Box::new(e)))?,
        )
    }

    async fn call(&self, to: Address, data: &[u8]) -> ReaderResult<Bytes> {
        let request = TransactionRequest::default()
            .to(to)
            .input(data.to_vec().into());
        Ok(alloy::providers::Provider::call(self, request)
            .await
            .map_err(|e| ReaderError(Box::new(e)))?)
    }
}
