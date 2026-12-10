use std::{borrow::Cow, fmt};

use alloy::primitives::Address;
use kohaku_tornadocash::Asset as CoreAsset;

/// An asset in a tornadocash pool.
///
/// See [`kohaku_tornadocash::Asset`] for more details.
#[derive(PartialEq, Eq, Hash, uniffi::Object)]
#[uniffi::export(Debug, Eq, Hash)]
pub struct Asset {
    pub(crate) inner: CoreAsset,
}

/// The kind of a tornadocash asset.
#[derive(Debug, PartialEq, Eq, uniffi::Enum)]
pub enum AssetKind {
    Native,
    Erc20,
}

#[uniffi::export]
impl Asset {
    /// Construct a native asset.
    #[uniffi::constructor]
    #[must_use]
    pub fn native(symbol: String, decimals: u8) -> Self {
        CoreAsset::Native {
            symbol: Cow::Owned(symbol),
            decimals,
        }
        .into()
    }

    /// Construct an ERC20 asset.
    #[uniffi::constructor]
    #[must_use]
    pub fn erc20(address: Address, symbol: String, decimals: u8) -> Self {
        CoreAsset::Erc20 {
            address,
            symbol: Cow::Owned(symbol),
            decimals,
        }
        .into()
    }

    /// Return native ETH.
    #[uniffi::constructor]
    #[must_use]
    pub fn eth() -> Self {
        CoreAsset::ETH.into()
    }

    /// Return native MATIC.
    #[uniffi::constructor]
    #[must_use]
    pub fn matic() -> Self {
        CoreAsset::MATIC.into()
    }

    /// Return the DAI token on Ethereum mainnet.
    #[uniffi::constructor]
    #[must_use]
    pub fn ethereum_dai() -> Self {
        CoreAsset::ETHEREUM_DAI.into()
    }

    /// Return the asset kind.
    #[must_use]
    pub fn kind(&self) -> AssetKind {
        match self.inner {
            CoreAsset::Native { .. } => AssetKind::Native,
            CoreAsset::Erc20 { .. } => AssetKind::Erc20,
        }
    }

    /// Return the asset symbol.
    #[must_use]
    pub fn symbol(&self) -> String {
        self.inner.symbol().to_owned()
    }

    /// Return the number of decimal places.
    #[must_use]
    pub fn decimals(&self) -> u8 {
        self.inner.decimals()
    }

    /// Return the ERC20 token address, or `None` for a native asset.
    #[must_use]
    pub fn address(&self) -> Option<Address> {
        self.inner.address()
    }
}

impl From<CoreAsset> for Asset {
    fn from(inner: CoreAsset) -> Self {
        Self { inner }
    }
}

impl fmt::Debug for Asset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_asset_kind_is_native() {
        assert_eq!(Asset::eth().kind(), AssetKind::Native);
    }

    #[test]
    fn erc20_asset_kind_is_erc20() {
        assert_eq!(Asset::ethereum_dai().kind(), AssetKind::Erc20);
    }
}
