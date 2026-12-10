use std::fmt;

use kohaku_tornadocash::Deposit as CoreDeposit;

use crate::{call::Call, note::Note, pool::Pool};

/// A tornadocash deposit.
///
/// See [`kohaku_tornadocash::Deposit`] for more details.
#[derive(uniffi::Object)]
#[uniffi::export(Debug)]
pub struct Deposit {
    pub(crate) inner: CoreDeposit,
}

#[uniffi::export]
impl Deposit {
    /// Construct a deposit of `note` into `pool`.
    #[uniffi::constructor]
    #[must_use]
    pub fn new(pool: &Pool, note: &Note) -> Self {
        Self {
            inner: CoreDeposit::new(&pool.inner, note.inner.clone()),
        }
    }

    /// Return the deposit call.
    #[must_use]
    pub fn deposit_data(&self) -> Call {
        self.inner.call().into()
    }

    /// Return the ERC20 approval call, or `None` for a native pool.
    ///
    /// This does not check the existing allowance.
    #[must_use]
    pub fn approval_data(&self) -> Option<Call> {
        self.inner.approval().map(Call::from)
    }
}

impl fmt::Debug for Deposit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}
