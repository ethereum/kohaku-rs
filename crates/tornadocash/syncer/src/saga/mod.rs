use kohaku_tornadocash::{Pool, event::Snapshot};
use tracing::info;

use self::{
    decode::{parse_chunk_events, verify_and_decompress_chunk},
    manifest::Manifest,
};
use crate::{Syncer, SyncerError};

mod decode;
mod manifest;

/// A syncer that reads pre-scraped event chunks published under the
/// [saga-sync](https://github.com/fatlabsxyz/saga-sync) protocol.
///
/// Fetches the protocol's manifest, verifies each overlapping chunk's sha256 digest against it,
/// and decodes the chunk's events into [`SyncEvent`](kohaku_tornadocash::event::SyncEvent)s.
///
/// Does not currently implement chunk caching or chunk signature verification.
pub struct SagaSyncer {
    client: reqwest::Client,
    base_url: String,
    retry_hot_chunk: bool,
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
enum SagaSyncError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("HTTP error: {0}")]
    HotChunkNotFound(#[source] reqwest::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Hex decode error: {0}")]
    Hex(#[from] hex::FromHexError),
    #[error("Gzip decode error: {0}")]
    Gzip(#[from] std::io::Error),
    #[error("Chunk is not valid UTF-8: {0}")]
    Utf8(#[from] std::str::Utf8Error),
    #[error("Event decode error: {0}")]
    EventDecode(#[from] alloy::sol_types::Error),
    #[error("Chunk digest mismatch: expected {expected}, got {actual}")]
    DigestMismatch { expected: String, actual: String },
    #[error("Chunk events out of order at line {index}")]
    OutOfOrder { index: usize },
    #[error("Event at block {block} outside chunk range [{from}, {to})")]
    OutOfRange { block: u64, from: u64, to: u64 },
    #[error("Field conversion error: {0}")]
    Field(#[from] kohaku_tornadocash::FieldNotInRangeError),
    #[error("Snapshot error: {0}")]
    Snapshot(#[from] kohaku_tornadocash::event::SnapshotError),
    #[error("Missing manifest entry for pool {0}")]
    MissingManifestEntry(Pool),
}

impl SagaSyncer {
    #[must_use]
    pub fn new(base_url: &str) -> Self {
        Self::with_client(reqwest::Client::new(), base_url)
    }

    /// `client` is the HTTP client for the manifest and chunk fetches.
    ///
    /// A later caller can pass a client that uses a proxy without this syncer knowing why.
    #[must_use]
    pub fn with_client(client: reqwest::Client, base_url: &str) -> Self {
        Self {
            client,
            base_url: base_url.trim_end_matches('/').to_string(),
            retry_hot_chunk: false,
        }
    }

    /// Refresh the manifest and retry the range once if its hot chunk returns 404.
    #[must_use]
    pub fn with_hot_chunk_retry(mut self) -> Self {
        self.retry_hot_chunk = true;
        self
    }
}

#[cfg_attr(native, async_trait::async_trait)]
#[cfg_attr(wasm, async_trait::async_trait(?Send))]
impl Syncer for SagaSyncer {
    async fn sync_range(
        &self,
        pools: &[Pool],
        from_block: u64,
        to_block: u64,
    ) -> Result<Vec<Snapshot>, SyncerError> {
        match self.sync(pools, from_block, to_block).await {
            Err(SagaSyncError::HotChunkNotFound(_)) if self.retry_hot_chunk => {
                // Start over so every pool uses the same manifest.
                self.sync(pools, from_block, to_block).await
            }
            result => result,
        }
        .map_err(SyncerError::other)
    }
}

impl SagaSyncer {
    async fn sync(
        &self,
        pools: &[Pool],
        from_block: u64,
        to_block: u64,
    ) -> Result<Vec<Snapshot>, SagaSyncError> {
        let manifest = self.fetch_manifest().await?;
        let mut snapshots = Vec::with_capacity(pools.len());
        for pool in pools {
            snapshots.push(
                self.sync_pool(&manifest, pool, from_block, to_block)
                    .await?,
            );
        }
        Ok(snapshots)
    }

    async fn sync_pool(
        &self,
        manifest: &Manifest,
        pool: &Pool,
        from_block: u64,
        to_block: u64,
    ) -> Result<Snapshot, SagaSyncError> {
        let key = stream_key(pool);

        let from = from_block.max(pool.deployed_block);
        let Some(entry) = manifest.available_protocols.get(&key) else {
            return Err(SagaSyncError::MissingManifestEntry(pool.clone()));
        };

        //? Chunk bounds are already half-open, so the last chunk's `to_block` is the exclusive
        //? end of everything this stream publishes.
        let published = entry.last_block().unwrap_or(pool.deployed_block);
        let range = from..to_block.min(published).max(from);

        info!("Syncing {} from {} to {}", pool, range.start, range.end);

        let overlapping = entry
            .chunks
            .iter()
            .map(|chunk| (chunk, false))
            .chain(entry.hot_head.iter().map(|chunk| (chunk, true)))
            .filter(|(chunk, _)| chunk.from_block < range.end && chunk.to_block > range.start);

        let mut events = Vec::new();
        for (chunk, is_hot) in overlapping {
            let gz_bytes = self.fetch_chunk_bytes(&chunk.file).await.map_err(|error| {
                if is_hot && error.status() == Some(reqwest::StatusCode::NOT_FOUND) {
                    SagaSyncError::HotChunkNotFound(error)
                } else {
                    SagaSyncError::Http(error)
                }
            })?;

            let decompressed = verify_and_decompress_chunk(&gz_bytes, chunk)?;

            let decoded = parse_chunk_events(&decompressed, chunk, range.clone())?;

            events.extend(decoded);
        }

        Ok(Snapshot::new(pool.clone(), range, events)?)
    }

    async fn fetch_manifest(&self) -> Result<Manifest, SagaSyncError> {
        let bytes = self
            .client
            .get(self.manifest_url())
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    async fn fetch_chunk_bytes(&self, file: &str) -> Result<Vec<u8>, reqwest::Error> {
        let bytes = self
            .client
            .get(self.chunk_url(file))
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?;
        Ok(bytes.to_vec())
    }

    fn manifest_url(&self) -> String {
        format!("{}/index.json", self.base_url)
    }

    fn chunk_url(&self, file: &str) -> String {
        format!("{}/{}", self.base_url, file)
    }
}

#[must_use]
fn stream_key(pool: &Pool) -> String {
    format!(
        "tornado-cash-{}-{}-{}",
        pool.chain_id,
        pool.symbol(),
        pool.amount()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_stream_key() {
        assert_eq!(
            stream_key(&Pool::ETHEREUM_ETHER_01),
            "tornado-cash-1-eth-0.1"
        );
    }
}
