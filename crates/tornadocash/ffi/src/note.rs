use std::{
    fmt,
    hash::{Hash, Hasher},
};

use alloy::primitives::Bytes;
use kohaku_tornadocash::{Field, Note as CoreNote, Nullifier, Secret};
use rand::{
    RngExt, SeedableRng,
    rngs::{StdRng, SysRng},
};

use crate::EntropyError;

/// A tornadocash deposit note.
///
/// See [`kohaku_tornadocash::Note`] for more details.
#[derive(PartialEq, Eq, uniffi::Object)]
#[uniffi::export(Debug, Eq, Hash)]
pub struct Note {
    pub(crate) inner: CoreNote,
}

#[uniffi::export]
impl Note {
    /// Generate a note using secure runtime randomness and the core distribution.
    ///
    /// # Errors
    ///
    /// Returns an error if system entropy is unavailable.
    #[uniffi::constructor]
    pub fn random() -> Result<Self, EntropyError> {
        let mut rng = StdRng::try_from_rng(&mut SysRng)?;
        Ok(rng.random::<CoreNote>().into())
    }

    /// Construct a note from two 31-byte, 0x-prefixed hex strings.
    #[uniffi::constructor]
    #[must_use]
    pub fn new(nullifier: Nullifier, secret: Secret) -> Self {
        CoreNote::new(nullifier, secret).into()
    }

    /// Return the nullifier encoded as hex.
    #[must_use]
    pub fn nullifier(&self) -> Nullifier {
        self.inner.nullifier
    }

    /// Return the secret encoded as hex.
    #[must_use]
    pub fn secret(&self) -> Secret {
        self.inner.secret
    }

    /// Return the 62-byte preimage encoded as hex.
    #[must_use]
    pub fn preimage(&self) -> Bytes {
        Bytes::copy_from_slice(&self.inner.preimage())
    }

    /// Compute the commitment encoded as hex.
    #[must_use]
    pub fn commitment(&self) -> Field {
        self.inner.commitment()
    }

    /// Compute the nullifier hash encoded as hex.
    ///
    /// This does not check whether the note has been spent.
    #[must_use]
    pub fn nullifier_hash(&self) -> Field {
        self.inner.nullifier_hash()
    }
}

impl From<CoreNote> for Note {
    fn from(inner: CoreNote) -> Self {
        Self { inner }
    }
}

impl fmt::Debug for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

// Hashes the nullifier and secret that `Eq` compares.
impl Hash for Note {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.inner.preimage().hash(state);
    }
}

#[cfg(test)]
mod tests {
    use std::hash::{BuildHasher, RandomState};

    use kohaku_tornadocash::{Nullifier, Secret};

    use super::Note;

    fn note() -> Note {
        Note::new(Nullifier::new([1; 31]), Secret::new([2; 31]))
    }

    #[test]
    fn equal_notes_hash_equally() {
        let hasher = RandomState::new();

        assert_eq!(hasher.hash_one(note()), hasher.hash_one(note()));
    }
}
