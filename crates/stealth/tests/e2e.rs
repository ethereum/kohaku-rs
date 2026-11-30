#![cfg(not(target_arch = "wasm32"))]

use alloy::{
    network::TransactionBuilder,
    node_bindings::Anvil,
    primitives::{Address, U256},
    providers::{Provider, ProviderBuilder, ext::AnvilApi},
    rpc::types::TransactionRequest,
    signers::local::PrivateKeySigner,
    sol_types::SolCall,
};
use futures::{TryStreamExt, pin_mut, stream};
use kohaku_fork_kit::stealth::deploy_stealth;
use kohaku_stealth::{
    ExportableSpendKey, FetchError, FetchEvent, ScanEvent, SchemeId3, StealthProviderExt,
    StealthScheme, StreamedEventConfig,
    contracts::{announce, register_keys},
    get_announcements, get_announcements_for_user,
};
use rand::{RngExt, SeedableRng, rngs::StdRng};

#[path = "../src/abis.rs"]
mod abis;
use abis::IERC5564Announcer;

#[path = "fixtures/mod.rs"]
mod fixtures;

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn receive_and_spend() -> anyhow::Result<()> {
    let anvil = Anvil::new().try_spawn()?;
    let url = anvil.endpoint_url();
    let funder = PrivateKeySigner::from(anvil.keys()[0].clone());
    let recipient = PrivateKeySigner::from(anvil.keys()[1].clone());
    let provider = ProviderBuilder::new()
        .wallet(funder.clone())
        .connect_http(url.clone())
        .erased();
    let recipient_provider = ProviderBuilder::new()
        .wallet(recipient.clone())
        .connect_http(url.clone());
    let deployment = deploy_stealth(provider.clone()).await?;
    let fixture = fixtures::Payment::load();
    let (meta_address, master_key, tracking_key) = fixtures::Payment::keys();
    assert!(
        provider
            .resolve_meta_address(&deployment, recipient.address())
            .await?
            .is_none()
    );

    recipient_provider
        .send_transaction(register_keys(&deployment, &meta_address))
        .await?
        .get_receipt()
        .await?;
    let registered = provider
        .resolve_meta_address(&deployment, recipient.address())
        .await?
        .expect("meta-address was registered");
    assert_eq!(
        SchemeId3::meta_to_bytes(&registered),
        fixture.meta_address.as_ref()
    );

    let announcement_receipt = provider
        .send_transaction(announce(&deployment, &fixture.announcement()))
        .await?
        .get_receipt()
        .await?;
    provider
        .send_transaction(
            TransactionRequest::default()
                .with_chain_id(deployment.chain_id)
                .with_to(fixture.stealth_address)
                .with_value(U256::from(1_000_000_000_000_000_000u128)),
        )
        .await?
        .get_receipt()
        .await?;

    let mut rng = StdRng::from_seed([0x52; 32]);
    let (other_meta_address, _, _) = SchemeId3::keygen(&rng.random::<[u8; 128]>())?;
    let other_announcement = SchemeId3::announce(&other_meta_address, &rng.random::<[u8; 64]>())?;
    provider
        .send_transaction(announce(&deployment, &other_announcement))
        .await?
        .get_receipt()
        .await?;

    for (scheme_id, metadata) in [
        (SchemeId3::SCHEME_ID + 1, fixture.metadata.to_vec()),
        (
            SchemeId3::SCHEME_ID,
            fixture.metadata[..fixture.metadata.len() - 1].to_vec(),
        ),
    ] {
        let call = IERC5564Announcer::announceCall {
            schemeId: U256::from(scheme_id),
            stealthAddress: fixture.stealth_address,
            ephemeralPubKey: fixture.ephemeral_pub_key.clone(),
            metadata: metadata.into(),
        };
        provider
            .send_transaction(
                TransactionRequest::default()
                    .with_to(deployment.announcer)
                    .with_input(call.abi_encode()),
            )
            .await?
            .get_receipt()
            .await?;
    }

    let unfunded_announcement = SchemeId3::announce(&registered, &rng.random::<[u8; 64]>())?;
    let unfunded_receipt = provider
        .send_transaction(announce(&deployment, &unfunded_announcement))
        .await?
        .get_receipt()
        .await?;

    // Advance past the announcements before fetching finalized logs.
    provider.anvil_mine(Some(64), None).await?;
    let fetched = get_announcements(
        &provider,
        deployment,
        0..=u64::MAX,
        StreamedEventConfig::default(),
    )
    .try_collect::<Vec<_>>()
    .await?;
    assert_eq!(
        fetched
            .iter()
            .filter(|event| matches!(event, FetchEvent::Announcement(_)))
            .count(),
        3
    );
    assert!(matches!(
        fetched.last(),
        Some(FetchEvent::RangeFetched {
            rejected_logs: 1,
            ..
        })
    ));

    let scanner = SchemeId3::bind(&tracking_key, &meta_address)?;
    let events = get_announcements_for_user(
        &scanner,
        stream::iter(fetched.into_iter().map(Ok::<_, FetchError>)),
    );
    pin_mut!(events);
    let mut matches = Vec::new();
    let mut completed = false;
    while let Some(event) = events.try_next().await? {
        assert!(!completed, "match followed range completion");
        match event {
            ScanEvent::Match(found) => matches.push(found),
            ScanEvent::RangeScanned { rejected_logs, .. } => {
                assert_eq!(rejected_logs, 1);
                completed = true;
            }
        }
    }
    assert!(completed);
    assert_eq!(matches.len(), 2);
    assert_eq!(matches[0].stealth_address(), fixture.stealth_address);
    assert_eq!(
        matches[0].record.transaction_hash,
        announcement_receipt.transaction_hash
    );
    assert_eq!(
        matches[1].stealth_address(),
        Address::from(unfunded_announcement.stealth_address)
    );
    assert_eq!(
        matches[1].record.transaction_hash,
        unfunded_receipt.transaction_hash
    );

    let private_key = SchemeId3::spend_key(&master_key, &matches[0].match_result)?;
    let spender = PrivateKeySigner::from_slice(SchemeId3::spend_key_bytes(&private_key))?;
    let balance_before = provider.get_balance(funder.address()).await?;
    let spender_provider = ProviderBuilder::new()
        .wallet(spender)
        .connect_http(url)
        .erased();
    spender_provider
        .send_transaction(
            TransactionRequest::default()
                .with_to(funder.address())
                .with_value(U256::from(1000)),
        )
        .await?
        .get_receipt()
        .await?;
    assert_eq!(
        provider.get_balance(funder.address()).await?,
        balance_before + U256::from(1000)
    );
    Ok(())
}
