#![cfg(all(feature = "saga-sync", not(target_arch = "wasm32")))]

use std::time::Duration;

use flate2::{Compression, write::GzEncoder};
use kohaku_tornadocash::Pool;
use kohaku_tornadocash_syncer::{Syncer, saga::SagaSyncer};
use serde_json::json;
use sha2::{Digest as _, Sha256};
use tokio::{
    io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader},
    net::TcpListener,
    time::timeout,
};

const POOL: Pool = Pool::SEPOLIA_ETHER_01;
const START: u64 = POOL.deployed_block;

fn manifest(file: &str, end: u64) -> Vec<u8> {
    json!({
        "availableProtocols": {
            "tornado-cash-11155111-eth-0.1": {
                "protocol": "tornado-cash",
                "chainId": "0xaa36a7",
                "trackedAddresses": [],
                "trackedEventTopics": [],
                "chunks": [],
                "hotHead": {
                    "fromBlock": format!("0x{START:x}"),
                    "toBlock": format!("0x{end:x}"),
                    "file": file,
                    "size": "0x0",
                    "digest": { "type": "sha256", "data": format!("0x{:x}", Sha256::digest(b"")) },
                },
            }
        }
    })
    .to_string()
    .into_bytes()
}

#[tokio::test]
async fn refreshes_manifest_after_a_hot_chunk_rotates() -> anyhow::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}", listener.local_addr()?);
    let chunk = GzEncoder::new(Vec::new(), Compression::default()).finish()?;
    let responses = [
        ("/index.json", "200 OK", manifest("old.hot.gz", START + 10)),
        ("/old.hot.gz", "404 Not Found", vec![]),
        ("/index.json", "200 OK", manifest("new.hot.gz", START + 20)),
        ("/new.hot.gz", "200 OK", chunk),
    ];
    let serve = async {
        for (path, status, body) in responses {
            let (socket, _) = listener.accept().await?;
            let mut socket = BufReader::new(socket);
            let mut line = String::new();
            socket.read_line(&mut line).await?;
            assert_eq!(line.split_whitespace().nth(1), Some(path));
            loop {
                line.clear();
                assert_ne!(socket.read_line(&mut line).await?, 0);
                if line == "\r\n" {
                    break;
                }
            }
            let header = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            socket.write_all(header.as_bytes()).await?;
            socket.write_all(&body).await?;
        }
        Ok::<_, anyhow::Error>(())
    };

    let client = reqwest::Client::builder().no_proxy().build()?;
    let syncer = SagaSyncer::with_client(client, &url).with_hot_chunk_retry();
    let sync = async { Ok(syncer.sync_range(&[POOL], START, START + 30).await?) };
    let ((), snapshots) = timeout(Duration::from_secs(5), async {
        tokio::try_join!(serve, sync)
    })
    .await??;
    assert_eq!(snapshots[0].range(), START..START + 20);
    assert_eq!(snapshots[0].events(), []);
    Ok(())
}
