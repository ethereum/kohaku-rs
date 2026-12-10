use std::{fmt, sync::Arc};

use alloy::primitives::Address;
use kohaku_tornadocash::Pool as CorePool;

use crate::{asset::Asset, note_string::NoteString};

/// A tornadocash pool.
///
/// See [`kohaku_tornadocash::Pool`] for more details.
#[derive(PartialEq, Eq, Hash, uniffi::Object)]
#[uniffi::export(Debug, Display, Eq, Hash)]
pub struct Pool {
    pub(crate) inner: CorePool,
}

#[uniffi::export]
impl Pool {
    /// Construct a non-canonical pool.
    #[uniffi::constructor(default(paymaster = None))]
    #[must_use]
    pub fn new(
        chain_id: u64,
        address: Address,
        asset: &Asset,
        amount_wei: u128,
        deployed_block: u64,
        paymaster: Option<Address>,
    ) -> Self {
        CorePool::new(
            chain_id,
            address,
            asset.inner.clone(),
            amount_wei,
            deployed_block,
            paymaster,
        )
        .into()
    }

    /// Whether this is an official Tornado Cash deployment.
    #[must_use]
    pub fn canonical(&self) -> bool {
        self.inner.canonical
    }

    /// Return the chain ID.
    #[must_use]
    pub fn chain_id(&self) -> u64 {
        self.inner.chain_id
    }

    /// Return the pool contract address.
    #[must_use]
    pub fn address(&self) -> Address {
        self.inner.address
    }

    /// Return the pool asset.
    #[must_use]
    pub fn asset(&self) -> Arc<Asset> {
        Arc::new(self.inner.asset.clone().into())
    }

    /// Return the deposit amount in the asset's base units.
    #[must_use]
    pub fn amount_wei(&self) -> u128 {
        self.inner.amount_wei
    }

    /// Return the block the pool was deployed at.
    #[must_use]
    pub fn deployed_block(&self) -> u64 {
        self.inner.deployed_block
    }

    /// Return the paymaster address, or `None` if the pool has none.
    #[must_use]
    pub fn paymaster(&self) -> Option<Address> {
        self.inner.paymaster
    }

    /// Return the pool ID.
    #[must_use]
    pub fn id(&self) -> String {
        self.inner.id()
    }

    /// Return the asset symbol.
    #[must_use]
    pub fn symbol(&self) -> String {
        self.inner.symbol().to_owned()
    }

    /// Return the deposit amount in whole units of the asset, e.g. `0.1`.
    #[must_use]
    pub fn amount(&self) -> String {
        self.inner.amount()
    }
}

/// Return every pool in the core catalog.
#[uniffi::export]
#[must_use]
pub fn known_pools() -> Vec<Arc<Pool>> {
    CorePool::POOLS
        .iter()
        .cloned()
        .map(|pool| Arc::new(pool.into()))
        .collect()
}

/// Find the known pool matching the note, or `None` if no pool matches.
#[uniffi::export]
#[must_use]
pub fn pool_from_note(note: &NoteString) -> Option<Arc<Pool>> {
    CorePool::from_note(&note.inner).map(|pool| Arc::new(pool.into()))
}

impl From<CorePool> for Pool {
    fn from(inner: CorePool) -> Self {
        Self { inner }
    }
}

impl fmt::Debug for Pool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

impl fmt::Display for Pool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_passes_each_argument_to_core() {
        let address = Address::with_last_byte(0xab);
        let paymaster = Address::with_last_byte(0xcd);

        let pool = Pool::new(1, address, &Asset::eth(), 2, 3, Some(paymaster));

        assert_eq!(
            pool.inner,
            CorePool::new(
                1,
                address,
                kohaku_tornadocash::Asset::ETH,
                2,
                3,
                Some(paymaster)
            )
        );
    }
}
