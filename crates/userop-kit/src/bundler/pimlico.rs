//! Pimlico-specific bundler methods.

use std::borrow::Cow;

use alloy::{
    eips::eip1559::Eip1559Estimation, providers::Provider, rpc::client::NoParams,
    transports::TransportResult,
};
use serde::Deserialize;

use crate::bundler::Bundler;

#[derive(Debug, Clone)]
pub struct Pimlico<P: Provider> {
    client: P,
    speed: PimlicoSpeed,
}

/// Gas prices Pimlico accepts, by inclusion speed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct PimlicoGasPrice {
    pub slow: Eip1559Estimation,
    pub standard: Eip1559Estimation,
    pub fast: Eip1559Estimation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PimlicoSpeed {
    Slow,
    Standard,
    Fast,
}

impl<P: Provider> Pimlico<P> {
    pub fn new(client: P) -> Self {
        Self {
            client,
            speed: PimlicoSpeed::Standard,
        }
    }

    pub fn with_speed(mut self, speed: PimlicoSpeed) -> Self {
        self.speed = speed;
        self
    }

    pub async fn gas_prices(&self) -> TransportResult<PimlicoGasPrice> {
        self.client
            .raw_request(
                Cow::Borrowed("pimlico_getUserOperationGasPrice"),
                NoParams::default(),
            )
            .await
    }
}

#[cfg_attr(native, async_trait::async_trait)]
#[cfg_attr(wasm, async_trait::async_trait(?Send))]
impl<P: Provider + Clone> Bundler for Pimlico<P> {
    fn root(&self) -> &alloy::providers::RootProvider {
        self.client.root()
    }

    async fn get_user_operation_fees(&self) -> TransportResult<Eip1559Estimation> {
        let gas_prices = self.gas_prices().await?;
        Ok(match self.speed {
            PimlicoSpeed::Slow => gas_prices.slow,
            PimlicoSpeed::Standard => gas_prices.standard,
            PimlicoSpeed::Fast => gas_prices.fast,
        })
    }
}
