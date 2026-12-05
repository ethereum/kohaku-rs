//! Errors returned by exported functions, one enum per core error. Every
//! variant carries the core error's message.

use kohaku_tornadocash::NoteError as CoreNoteError;
use rand::rngs::SysError;

/// Mirrors [`kohaku_tornadocash::NoteError`].
#[derive(Debug, thiserror::Error, uniffi::Error)]
#[non_exhaustive]
pub enum NoteError {
    #[error("{message}")]
    InvalidFormat { message: String },

    #[error("{message}")]
    InvalidChainId { message: String },

    #[error("{message}")]
    InvalidHex { message: String },

    /// A core error this enum has no variant for.
    #[error("{message}")]
    Other { message: String },
}

impl From<CoreNoteError> for NoteError {
    fn from(error: CoreNoteError) -> Self {
        let message = error.to_string();
        match error {
            CoreNoteError::InvalidFormat => Self::InvalidFormat { message },
            CoreNoteError::InvalidChainId => Self::InvalidChainId { message },
            CoreNoteError::InvalidHex(_) => Self::InvalidHex { message },
            _ => Self::Other { message },
        }
    }
}

/// System entropy was unavailable.
#[derive(Debug, thiserror::Error, uniffi::Error)]
#[non_exhaustive]
pub enum EntropyError {
    #[error("{message}")]
    Unavailable { message: String },
}

impl From<SysError> for EntropyError {
    fn from(error: SysError) -> Self {
        Self::Unavailable {
            message: error.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use kohaku_tornadocash::NoteError as CoreNoteError;

    use super::NoteError;

    #[test]
    fn note_errors_map_to_the_matching_variant() {
        assert!(matches!(
            NoteError::from(CoreNoteError::InvalidFormat),
            NoteError::InvalidFormat { .. }
        ));
        assert!(matches!(
            NoteError::from(CoreNoteError::InvalidChainId),
            NoteError::InvalidChainId { .. }
        ));
        assert!(matches!(
            NoteError::from(CoreNoteError::InvalidHex(hex::FromHexError::OddLength)),
            NoteError::InvalidHex { .. }
        ));
    }
}
