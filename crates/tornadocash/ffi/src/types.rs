//! Foreign types that cross the FFI as strings: `0x`-prefixed hex in the same
//! formats as the wasm crate, or decimal for integers wider than 64 bits.

use std::{array::TryFromSliceError, str::FromStr};

use alloy::primitives::{Address, B256, Bytes, U256};
use kohaku_tornadocash::{Field, Nullifier, Secret};

#[derive(Debug, thiserror::Error)]
pub(crate) enum HexError {
    #[error("Hex must start with 0x")]
    MissingPrefix,

    #[error("Invalid hex: {0}")]
    InvalidHex(#[from] hex::FromHexError),

    #[error("Invalid byte length: {0}")]
    InvalidLength(#[from] TryFromSliceError),

    #[error("Field not in range")]
    InvalidField,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum DecimalError {
    #[error("Decimal must be non-empty ASCII digits")]
    NotDigits,

    #[error("Decimal out of range")]
    OutOfRange,
}

fn encode(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(bytes))
}

fn decode(text: &str) -> Result<Vec<u8>, HexError> {
    let text = text.strip_prefix("0x").ok_or(HexError::MissingPrefix)?;
    Ok(hex::decode(text)?)
}

fn decode_field(text: &str) -> Result<Field, HexError> {
    let bytes: [u8; 32] = decode(text)?.as_slice().try_into()?;
    Field::try_from(B256::from(bytes)).map_err(|_| HexError::InvalidField)
}

fn decode_fixed<T>(text: &str) -> Result<T, HexError>
where
    T: for<'a> TryFrom<&'a [u8], Error = TryFromSliceError>,
{
    Ok(T::try_from(decode(text)?.as_slice())?)
}

fn decode_decimal<T: FromStr>(text: &str) -> Result<T, DecimalError> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(DecimalError::NotDigits);
    }
    text.parse().map_err(|_| DecimalError::OutOfRange)
}

uniffi::custom_type!(Address, String, {
    remote,
    lower: |value| value.to_checksum(None),
    try_lift: |text| Ok(decode_fixed(&text)?),
});

uniffi::custom_type!(U256, String, {
    remote,
    lower: |value| value.to_string(),
    try_lift: |text| Ok(decode_decimal(&text)?),
});

uniffi::custom_type!(u128, String, {
    remote,
    lower: |value| value.to_string(),
    try_lift: |text| Ok(decode_decimal(&text)?),
});

uniffi::custom_type!(Bytes, String, {
    remote,
    lower: |value| encode(&value),
    try_lift: |text| Ok(decode(&text).map(Bytes::from)?),
});

uniffi::custom_type!(Field, String, {
    remote,
    lower: |value| value.to_string(),
    try_lift: |text| Ok(decode_field(&text)?),
});

uniffi::custom_type!(Nullifier, String, {
    remote,
    lower: |value| encode(value.as_bytes()),
    try_lift: |text| Ok(decode_fixed(&text)?),
});

uniffi::custom_type!(Secret, String, {
    remote,
    lower: |value| encode(value.as_bytes()),
    try_lift: |text| Ok(decode_fixed(&text)?),
});

#[cfg(test)]
mod tests {
    use alloy::primitives::U256;
    use kohaku_tornadocash::{Field, Secret};

    use super::{
        DecimalError, HexError, decode, decode_decimal, decode_field, decode_fixed, encode,
    };

    #[test]
    fn rejects_hex_without_prefix() {
        assert!(matches!(decode("00"), Err(HexError::MissingPrefix)));
    }

    #[test]
    fn rejects_secret_with_incorrect_byte_length() {
        for length in [30, 32] {
            let text = encode(&vec![0; length]);

            assert!(matches!(
                decode_fixed::<Secret>(&text),
                Err(HexError::InvalidLength(_))
            ));
        }
    }

    #[test]
    fn rejects_field_with_incorrect_byte_length() {
        for length in [0, 31, 33] {
            let text = encode(&vec![0; length]);

            assert!(matches!(
                decode_field(&text),
                Err(HexError::InvalidLength(_))
            ));
        }
    }

    #[test]
    fn rejects_field_out_of_core_range() {
        assert!(matches!(
            decode_field(&encode(&[0xff; 32])),
            Err(HexError::InvalidField)
        ));
    }

    #[test]
    fn decodes_field_with_leading_zeros() {
        let text = format!("0x{}AB", "00".repeat(31));

        assert_eq!(
            decode_field(&text).unwrap(),
            Field::try_from(U256::from(0xab)).unwrap()
        );
    }

    #[test]
    fn rejects_empty_decimal() {
        assert!(matches!(
            decode_decimal::<U256>(""),
            Err(DecimalError::NotDigits)
        ));
    }

    #[test]
    fn rejects_signed_decimal() {
        assert!(matches!(
            decode_decimal::<u128>("+1"),
            Err(DecimalError::NotDigits)
        ));
    }
}
