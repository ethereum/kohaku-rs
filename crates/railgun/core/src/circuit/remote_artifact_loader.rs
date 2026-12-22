use std::{
    collections::VecDeque,
    io::Cursor,
    sync::{Arc, Mutex},
};

use ark_bn254::{Bn254, Fr};
use ark_circom::index::NPIndex;
use ark_groth16::ProvingKey;
use ark_serialize::CanonicalDeserialize;
use tracing::info;

use crate::crypto::serializable_np_index::SerializableNpIndex;

#[derive(Clone)]
pub struct RemoteArtifactLoader {
    base_url: String,
    client: reqwest::Client,
    cache: Arc<Mutex<Cache>>,
}

struct Cache {
    entries: VecDeque<(String, Vec<u8>)>,
    total_bytes: usize,
    max_bytes: usize,
}

impl Cache {
    fn new(max_bytes: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            total_bytes: 0,
            max_bytes,
        }
    }

    fn get(&self, url: &str) -> Option<Vec<u8>> {
        self.entries
            .iter()
            .find(|(k, _)| k == url)
            .map(|(_, v)| v.clone())
    }

    fn insert(&mut self, url: String, data: Vec<u8>) {
        let size = data.len();
        self.entries.push_back((url, data));
        self.total_bytes += size;
        while self.total_bytes > self.max_bytes {
            if let Some((_, evicted)) = self.entries.pop_front() {
                self.total_bytes -= evicted.len();
            } else {
                break;
            }
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[allow(clippy::enum_variant_names)]
pub enum RemoteArtifactLoaderError {
    #[error("HTTP error: {0}")]
    HttpError(#[from] reqwest::Error),
    #[error("Deserialization error: {0}")]
    DeserializationError(#[from] ark_serialize::SerializationError),
    #[error("Decompression error: {0}")]
    DecompressionError(#[from] std::io::Error),
}

impl Default for RemoteArtifactLoader {
    fn default() -> Self {
        // kassandraoftroy/kohaku-artifacts, pinned to a commit (never a branch) so the files
        // cannot change under a release: transaction circuits as in
        // Robert-MacWha/privacy-protocol-artifacts, POI circuits regenerated from
        // railgun-ppoi-circuit-artifacts 0.0.1 with bin/convert_artifacts.rs (see
        // artifacts/railgun/poi/PROVENANCE.md there). To update: regenerate, push, and bump the
        // commit here.
        //
        // raw.githubusercontent.com serves the files directly with
        // `access-control-allow-origin: *`. The github.com/.../raw/ form 301-redirects with no
        // CORS header, which fails browser (wasm) fetches.
        Self::new(
            "https://raw.githubusercontent.com/kassandraoftroy/kohaku-artifacts/98e6a5255ae4a12bcc1fdaa8ba3bfcf2e805166d/artifacts/",
        )
    }
}

impl RemoteArtifactLoader {
    pub fn new(base_url: &str) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            client: reqwest::Client::new(),
            cache: Arc::new(Mutex::new(Cache::new(64 * 1024 * 1024))),
        }
    }

    pub async fn load_wasm(
        &self,
        circuit_name: &str,
    ) -> Result<Vec<u8>, RemoteArtifactLoaderError> {
        info!("Downloading WASM: {}", circuit_name);
        let url = format!("{}/{}/wasm.br", self.base_url, circuit_name);
        let compressed = self.fetch(&url).await?;
        Ok(decompress(&compressed)?)
    }

    pub async fn load_proving_key(
        &self,
        circuit_name: &str,
    ) -> Result<ProvingKey<Bn254>, RemoteArtifactLoaderError> {
        info!("Downloading proving key: {}", circuit_name);
        let url = format!("{}/{}/proving_key.bin.br", self.base_url, circuit_name);
        let compressed = self.fetch(&url).await?;
        let bytes = decompress(&compressed)?;
        let pk = ProvingKey::<Bn254>::deserialize_uncompressed_unchecked(Cursor::new(bytes))?;
        Ok(pk)
    }

    pub async fn load_matrices(
        &self,
        circuit_name: &str,
    ) -> Result<NPIndex<Fr>, RemoteArtifactLoaderError> {
        info!("Downloading matrices: {}", circuit_name);
        let url = format!("{}/{}/matrices.bin.br", self.base_url, circuit_name);
        let compressed = self.fetch(&url).await?;
        let bytes = decompress(&compressed)?;
        let matrices =
            SerializableNpIndex::<Fr>::deserialize_uncompressed_unchecked(Cursor::new(bytes))?;
        Ok(matrices.into())
    }

    async fn fetch(&self, url: &str) -> Result<Vec<u8>, reqwest::Error> {
        if let Some(cached) = self.cache.lock().unwrap().get(url) {
            return Ok(cached);
        }
        let data = self
            .client
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?
            .to_vec();
        self.cache
            .lock()
            .unwrap()
            .insert(url.to_string(), data.clone());
        Ok(data)
    }
}

fn decompress(data: &[u8]) -> Result<Vec<u8>, std::io::Error> {
    let mut out = Vec::new();
    brotli::BrotliDecompress(&mut &data[..], &mut out)?;
    Ok(out)
}

#[cfg(all(test, native))]
mod tests {
    use std::{io::Read, time::Duration};

    use tokio::{
        io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
        net::TcpListener,
    };

    use super::*;

    #[tokio::test]
    async fn failed_artifact_response_is_not_cached() {
        let artifact = b"test WASM artifact";
        let mut compressed = Vec::new();
        brotli::CompressorReader::new(artifact.as_slice(), 4096, 4, 22)
            .read_to_end(&mut compressed)
            .unwrap();

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            for (status, body) in [
                ("503 Service Unavailable", b"try again".as_slice()),
                ("200 OK", compressed.as_slice()),
            ] {
                let (socket, _) = listener.accept().await.unwrap();
                let mut lines = BufReader::new(socket).lines();
                while !lines.next_line().await.unwrap().unwrap().is_empty() {}
                let mut socket = lines.into_inner().into_inner();
                let headers = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                socket.write_all(headers.as_bytes()).await.unwrap();
                socket.write_all(body).await.unwrap();
            }
        });

        let loader = RemoteArtifactLoader {
            client: reqwest::Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(5))
                .build()
                .unwrap(),
            ..RemoteArtifactLoader::new(&base_url)
        };
        let first = loader.load_wasm("test").await;
        let second = loader.load_wasm("test").await;
        assert!(
            matches!(&first, Err(RemoteArtifactLoaderError::HttpError(err))
                if err.status() == Some(reqwest::StatusCode::SERVICE_UNAVAILABLE)),
            "expected an HTTP 503 followed by a successful retry, got {first:?} and {second:?}"
        );
        assert_eq!(second.unwrap(), artifact);
        server.await.unwrap();
    }
}
