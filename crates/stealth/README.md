# kohaku-stealth

Rust SDK for the hybrid stealth address scheme proposed in
[ERC-8441](https://github.com/ethereum/ERCs/pull/2059).
Announcements use [ERC-5564](https://eips.ethereum.org/EIPS/eip-5564).

## Announcements

### Decode a meta-address

Decode the recipient's meta-address:

```rust
use kohaku_stealth::{MetaAddress, SchemeId3, StealthScheme};

fn parse_recipient(bytes: &[u8]) -> Option<MetaAddress> {
    SchemeId3::meta_from_bytes(bytes)
}
```

To look it up in ERC-6538, import `StealthProviderExt` and call
`provider.resolve_meta_address(&deployment, registrant).await`. This returns
`Ok(None)` if no meta-address is registered.

### Prepare announcement

Generate a stealth address and prepare its announcement transaction:

```rust
use alloy::{primitives::Address, rpc::types::TransactionRequest};
use kohaku_stealth::{Deployment, MetaAddress, SchemeId3, StealthScheme, contracts::announce};

fn prepare_announcement(
    deployment: &Deployment,
    recipient: &MetaAddress,
) -> Result<(Address, TransactionRequest), kohaku_stealth::StealthSchemeError> {
    let announcement = SchemeId3::announce_random(recipient)?;
    let address = Address::from(announcement.stealth_address);
    let transaction = announce(deployment, &announcement);
    Ok((address, transaction))
}
```

Sign and send `transaction` with Alloy. After it succeeds, fund `address`.
If funding fails, retry to the same address. Save each transaction hash before
waiting for a receipt. After a timeout, check its status before resending.

`SchemeId3::announce` takes a 64-byte seed. Reusing a seed repeats
the ephemeral key and, for the same recipient, the stealth address. Use
`SchemeId3::announce_random` for new announcements.

## Scan for announcements

Create a scanner from the tracking key and meta-address with `SchemeId3::bind`.

```rust
use alloy::{
    providers::ProviderBuilder, rpc::client::RpcClient, transports::layers::RetryBackoffLayer,
};
use futures::{TryStreamExt, pin_mut};
use kohaku_stealth::{
    Deployment, ScanEvent, Scanner, StreamedEventConfig, get_announcements,
    get_announcements_for_user,
};

async fn scan_for_announcements(
    rpc_url: &str,
    deployment: Deployment,
    scanner: &Scanner,
    from_block: u64,
) -> Result<(), Box<dyn std::error::Error>> {
    let client = RpcClient::builder()
        .layer(RetryBackoffLayer::new(3, 250, 1_000))
        .http(rpc_url.parse()?);
    let provider = ProviderBuilder::new().connect_client(client);
    let announcements = get_announcements(
        &provider,
        deployment,
        from_block..=u64::MAX,
        StreamedEventConfig {
            max_retries: 0,
            ..Default::default()
        },
    );
    let events = get_announcements_for_user(scanner, announcements);
    pin_mut!(events);

    while let Some(event) = events.try_next().await? {
        match event {
            ScanEvent::Match(matched) => {
                println!(
                    "{} in {}",
                    matched.stealth_address(),
                    matched.record.transaction_hash
                );
            }
            ScanEvent::RangeScanned {
                range,
                rejected_logs,
            } => {
                println!("scanned {range:?}; rejected {rejected_logs} malformed payloads");
            }
        }
    }
    Ok(())
}
```

Scanning stops at the finalized block. Start at the announcer's deployment block
unless you know when the recipient's keys were first used. Check funding separately.

Save matches before recording the completed range from `RangeScanned`.
Rescan unfinished ranges and skip logs already saved.

The example uses Alloy for retries. Keep `StreamedEventConfig.max_retries = 0`
on browsers. Native retries need a Tokio runtime with time enabled. Retry limits
apply per RPC request; failed ranges may be split and queried again.

## Derive keys

Derive keys from a 32-byte secret, such as one your wallet derives from its recovery phrase. `keygen` returns the meta-address, master key and tracking key:

```rust
use kohaku_stealth::{Keys, SchemeId3, StealthScheme, StealthSchemeError, keygen_seed};

fn derive_keys(secret: &[u8; 32]) -> Result<Keys<SchemeId3>, StealthSchemeError> {
    let seed = keygen_seed(
        secret,
        SchemeId3::SCHEME_ID,
        SchemeId3::NAME.as_bytes(),
        0,
        SchemeId3::KEYGEN_SEED_BYTES,
    )?;
    SchemeId3::keygen(&seed)
}
```

### Derive signer

```rust
use alloy::signers::local::PrivateKeySigner;
use kohaku_stealth::{ExportableSpendKey, Master, MatchedStealthAddress, SchemeId3, StealthScheme};

fn derive_signer(
    master_key: &Master,
    matched: &MatchedStealthAddress,
) -> Result<PrivateKeySigner, Box<dyn std::error::Error>> {
    let key = SchemeId3::spend_key(master_key, &matched.match_result)?;
    let signer = PrivateKeySigner::from_slice(SchemeId3::spend_key_bytes(&key))?;
    Ok(signer)
}
```

### Handling secrets

The seed from `keygen_seed` and `SpendKey` clear their buffers on drop. A signer may keep its
own copy of the key.

## Imports and errors

Import `StealthScheme` to call `SchemeId3` functions such as `keygen`, `bind`, `scan`,
`spend_key` and `meta_from_bytes`, and `ExportableSpendKey` to call `spend_key_bytes`. Their errors are `StealthSchemeError`.

## Tests

See [tests/README.md][tests] for native and browser commands, fixture sources,
and update instructions.

[tests]: https://github.com/ethereum/kohaku-rs/blob/master/crates/stealth/tests/README.md
