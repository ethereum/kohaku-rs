//! Byte oriented WASM bindings for the kohaku-stealth ERC-8441 scheme 3 client.
//! Every byte input and output is a Uint8Array. Errors are thrown as JavaScript Errors.

use alloy::primitives::Address;
use kohaku_stealth::scheme3::{
    Account, Announcement, ExportableSpendKey, Keys, Master, Match, MetaAddress, Scanner, SchemeId3,
    StealthScheme, Tracking, keygen_seed,
};
use serde::Serialize;
use tsify::{Ts, Tsify};
use wasm_bindgen::prelude::*;
use zeroize::Zeroizing;

/// 128-byte ERC-8441 keygen seed.
const KEYGEN_SEED_BYTES: usize = 128;
/// Tracking key: viewing_ec(32) || d(32) || z(32).
const TRACKING_KEY_BYTES: usize = 96;

fn err(message: impl core::fmt::Display) -> JsError {
    JsError::new(&message.to_string())
}

fn fixed<const N: usize>(bytes: &[u8], label: &str) -> Result<[u8; N], JsError> {
    bytes
        .try_into()
        .map_err(|_| err(format!("{label} must be {N} bytes, got {}", bytes.len())))
}

fn meta_from_bytes(bytes: &[u8]) -> Result<MetaAddress, JsError> {
    SchemeId3::meta_from_bytes(bytes).ok_or_else(|| err("malformed scheme 3 meta-address"))
}

fn tracking_from_bytes(bytes: &[u8]) -> Result<Tracking, JsError> {
    if bytes.len() != TRACKING_KEY_BYTES {
        return Err(err(format!(
            "tracking key must be {TRACKING_KEY_BYTES} bytes, got {}",
            bytes.len()
        )));
    }
    Ok(Tracking {
        viewing_ec_seed: Some(Zeroizing::new(fixed::<32>(&bytes[..32], "viewing key")?)),
        kem_seed: Zeroizing::new(bytes[32..].to_vec()),
    })
}

fn checksum(address: &[u8; 20]) -> String {
    Address::from(*address).to_checksum(None)
}

/// Keys of one scheme 3 recipient.
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct Scheme3Keys {
    /// spending_pk || viewing_pk_ec || ek, the ERC-6538 meta-address.
    #[tsify(type = "Uint8Array")]
    pub meta_address: Vec<u8>,
    /// spending_sk, 32 bytes.
    #[tsify(type = "Uint8Array")]
    pub spending_key: Vec<u8>,
    /// viewing_ec || d || z, 96 bytes.
    #[tsify(type = "Uint8Array")]
    pub tracking_key: Vec<u8>,
}

fn keys_out((meta, master, tracking): Keys<SchemeId3>) -> Result<Scheme3Keys, JsError> {
    let viewing = master
        .viewing_ec_seed
        .as_ref()
        .ok_or_else(|| err("scheme 3 master has no viewing key"))?;
    let mut tracking_key = Vec::with_capacity(TRACKING_KEY_BYTES);
    tracking_key.extend_from_slice(viewing.as_slice());
    tracking_key.extend_from_slice(&tracking.kem_seed);
    Ok(Scheme3Keys {
        meta_address: SchemeId3::meta_to_bytes(&meta),
        spending_key: master.spending_seed.to_vec(),
        tracking_key,
    })
}

fn keys_ts(keys: Keys<SchemeId3>) -> Result<Ts<Scheme3Keys>, JsError> {
    keys_out(keys)?.into_ts().map_err(err)
}

/// A generated payment: what the sender pays and announces.
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct Scheme3Payment {
    /// Always 3.
    pub scheme_id: u32,
    /// The one-time address to pay, 0x hex, EIP-55 checksummed.
    pub stealth_address: String,
    /// epk || ct.
    #[tsify(type = "Uint8Array")]
    pub ephemeral_pub_key: Vec<u8>,
    /// The view tag, metadata[0].
    pub view_tag: u8,
    /// The view tag byte.
    #[tsify(type = "Uint8Array")]
    pub metadata: Vec<u8>,
}

fn payment_out(announcement: &Announcement) -> Scheme3Payment {
    let (stealth_address, ephemeral_pub_key, metadata) =
        SchemeId3::announcement_to_bytes(announcement);
    Scheme3Payment {
        scheme_id: SchemeId3::SCHEME_ID as u32,
        stealth_address: checksum(&stealth_address),
        ephemeral_pub_key,
        view_tag: metadata.first().copied().unwrap_or_default(),
        metadata,
    }
}

/// A scan match.
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct Scheme3Match {
    /// The matched stealth address, 0x hex, EIP-55 checksummed.
    pub stealth_address: String,
}

fn scan_one(
    scanner: &Scanner,
    stealth_address: &[u8],
    ephemeral_pub_key: &[u8],
    metadata: &[u8],
) -> Option<Match> {
    let address: [u8; 20] = stealth_address.try_into().ok()?;
    let announcement = SchemeId3::announcement_from_bytes(&address, ephemeral_pub_key, metadata)?;
    SchemeId3::scan(scanner, &announcement)
}

fn keys_from_master(master: &[u8; 32], index: u64) -> Result<Keys<SchemeId3>, JsError> {
    let seed = keygen_seed(
        master,
        SchemeId3::SCHEME_ID,
        SchemeId3::NAME.as_bytes(),
        index,
        SchemeId3::KEYGEN_SEED_BYTES,
    )
    .map_err(err)?;
    SchemeId3::keygen(&seed).map_err(err)
}

/// Derives scheme 3 keys from a 128-byte keygen seed.
///
/// # Errors
///
/// Throws if the seed is not 128 bytes or key generation rejects it.
#[wasm_bindgen(js_name = scheme3KeysFromSeed)]
pub fn scheme3_keys_from_seed(seed: &[u8]) -> Result<Ts<Scheme3Keys>, JsError> {
    if seed.len() != KEYGEN_SEED_BYTES {
        return Err(err(format!(
            "keygen seed must be {KEYGEN_SEED_BYTES} bytes, got {}",
            seed.len()
        )));
    }
    keys_ts(SchemeId3::keygen(seed).map_err(err)?)
}

/// Derives scheme 3 keys from a 32-byte master secret and an index, with the keygen seed
/// derivation of Account::from_secret in kohaku-stealth (which uses index 0).
///
/// # Errors
///
/// Throws if the master is not 32 bytes or the derivation fails.
#[wasm_bindgen(js_name = scheme3KeysFromMaster)]
pub fn scheme3_keys_from_master(master: &[u8], index: u32) -> Result<Ts<Scheme3Keys>, JsError> {
    let master: [u8; 32] = fixed(master, "master")?;
    if index == 0 {
        // Same path as the Rust SDK, so both cannot drift apart.
        let account = Account::from_secret(&master).map_err(err)?;
        let keys = keys_from_master(&master, 0)?;
        if SchemeId3::meta_to_bytes(account.meta_address()) != SchemeId3::meta_to_bytes(&keys.0) {
            return Err(err("account derivation mismatch"));
        }
        return keys_ts(keys);
    }
    keys_ts(keys_from_master(&master, u64::from(index))?)
}

fn scheme3_keys_from_master_inner(master: &[u8], index: u32) -> Result<Scheme3Keys, JsError> {
    let master: [u8; 32] = fixed(master, "master")?;
    keys_out(keys_from_master(&master, u64::from(index))?)
}

/// The scheme 3 meta-address for a 32-byte master secret and an index.
///
/// # Errors
///
/// Throws if the master is not 32 bytes or the derivation fails.
#[wasm_bindgen(js_name = scheme3MetaAddressFromMaster)]
pub fn scheme3_meta_address_from_master(master: &[u8], index: u32) -> Result<Vec<u8>, JsError> {
    Ok(scheme3_keys_from_master_inner(master, index)?.meta_address)
}

/// Checks that bytes are a well formed scheme 3 meta-address. Returns the canonical bytes.
///
/// # Errors
///
/// Throws if the bytes are not a scheme 3 meta-address.
#[wasm_bindgen(js_name = scheme3ParseMetaAddress)]
pub fn scheme3_parse_meta_address(meta_address: &[u8]) -> Result<Vec<u8>, JsError> {
    Ok(SchemeId3::meta_to_bytes(&meta_from_bytes(meta_address)?))
}

/// Sender: generates a fresh one-time address and announcement for a recipient meta-address.
///
/// # Errors
///
/// Throws if the meta-address is malformed or randomness is unavailable.
#[wasm_bindgen(js_name = scheme3Send)]
pub fn scheme3_send(meta_address: &[u8]) -> Result<Ts<Scheme3Payment>, JsError> {
    let meta = meta_from_bytes(meta_address)?;
    let announcement = SchemeId3::announce_random(&meta).map_err(err)?;
    payment_out(&announcement).into_ts().map_err(err)
}

/// Sender with fixed randomness, for test vectors only: esk(32) || m(32).
///
/// # Errors
///
/// Throws if the meta-address is malformed, or the randomness is not 64 bytes or is rejected.
#[wasm_bindgen(js_name = scheme3SendWithRandomness)]
pub fn scheme3_send_with_randomness(
    meta_address: &[u8],
    randomness: &[u8],
) -> Result<Ts<Scheme3Payment>, JsError> {
    let meta = meta_from_bytes(meta_address)?;
    if randomness.len() != 64 {
        return Err(err(format!(
            "randomness must be 64 bytes (esk || m), got {}",
            randomness.len()
        )));
    }
    let announcement = SchemeId3::announce(&meta, randomness).map_err(err)?;
    payment_out(&announcement).into_ts().map_err(err)
}

/// Recipient: checks one announcement with the 96-byte tracking key. Returns the match, or
/// undefined when the announcement is not for this recipient or is malformed.
///
/// # Errors
///
/// Throws if the tracking key or meta-address is malformed or they do not belong together.
#[wasm_bindgen(js_name = scheme3Scan)]
pub fn scheme3_scan(
    tracking_key: &[u8],
    meta_address: &[u8],
    stealth_address: &[u8],
    ephemeral_pub_key: &[u8],
    metadata: &[u8],
) -> Result<Option<Ts<Scheme3Match>>, JsError> {
    let meta = meta_from_bytes(meta_address)?;
    let tracking = tracking_from_bytes(tracking_key)?;
    let scanner = SchemeId3::bind(&tracking, &meta).map_err(err)?;
    scan_one(&scanner, stealth_address, ephemeral_pub_key, metadata)
        .map(|m| {
            Scheme3Match {
                stealth_address: checksum(&m.stealth_address),
            }
            .into_ts()
            .map_err(err)
        })
        .transpose()
}

/// Recipient: the one-time spending key of an announcement, from spending_sk and the 96-byte
/// tracking key. Scans first, so it throws when the announcement is not for these keys.
///
/// # Errors
///
/// Throws if the keys are malformed, the tracking key does not match the meta-address, or the
/// announcement was not paid to these keys.
#[wasm_bindgen(js_name = scheme3RecoverSpendingKey)]
pub fn scheme3_recover_spending_key(
    spending_key: &[u8],
    tracking_key: &[u8],
    meta_address: &[u8],
    stealth_address: &[u8],
    ephemeral_pub_key: &[u8],
    metadata: &[u8],
) -> Result<Vec<u8>, JsError> {
    let meta = meta_from_bytes(meta_address)?;
    let tracking = tracking_from_bytes(tracking_key)?;
    let scanner = SchemeId3::bind(&tracking, &meta).map_err(err)?;
    let matched = scan_one(&scanner, stealth_address, ephemeral_pub_key, metadata)
        .ok_or_else(|| err("announcement was not paid to these keys"))?;
    let spending: [u8; 32] = fixed(spending_key, "spending key")?;
    let master = Master {
        spending_seed: Zeroizing::new(spending),
        viewing_ec_seed: tracking.viewing_ec_seed.clone(),
        kem_seed: tracking.kem_seed.clone(),
    };
    let key = SchemeId3::spend_key(&master, &matched).map_err(err)?;
    Ok(SchemeId3::spend_key_bytes(&key).to_vec())
}

/// Recipient: the one-time spending key of an announcement, from the 128-byte keygen seed.
///
/// # Errors
///
/// Throws if the seed is malformed or the announcement was not paid to these keys.
#[wasm_bindgen(js_name = scheme3RecoverSpendingKeyFromSeed)]
pub fn scheme3_recover_spending_key_from_seed(
    seed: &[u8],
    stealth_address: &[u8],
    ephemeral_pub_key: &[u8],
    metadata: &[u8],
) -> Result<Vec<u8>, JsError> {
    if seed.len() != KEYGEN_SEED_BYTES {
        return Err(err(format!(
            "keygen seed must be {KEYGEN_SEED_BYTES} bytes, got {}",
            seed.len()
        )));
    }
    let keys = keys_out(SchemeId3::keygen(seed).map_err(err)?)?;
    scheme3_recover_spending_key(
        &keys.spending_key,
        &keys.tracking_key,
        &keys.meta_address,
        stealth_address,
        ephemeral_pub_key,
        metadata,
    )
}

/// The ERC-5564 schemeId implemented here.
#[wasm_bindgen(js_name = scheme3SchemeId)]
#[must_use]
pub fn scheme3_scheme_id() -> u32 {
    SchemeId3::SCHEME_ID as u32
}
