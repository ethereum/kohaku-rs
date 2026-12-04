#![cfg(all(feature = "saga-sync", not(target_arch = "wasm32")))]

use std::{
    io::{BufRead as _, BufReader, ErrorKind, Write as _},
    net::TcpListener,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use flate2::{Compression, write::GzEncoder};
use kohaku_tornadocash::Pool;
use kohaku_tornadocash_syncer::{Syncer, saga::SagaSyncer};
use serde_json::json;
use sha2::{Digest as _, Sha256};

const POOL: Pool = Pool::SEPOLIA_ETHER_01;
const START: u64 = POOL.deployed_block;

type Response = (&'static str, &'static str, Vec<u8>);

fn manifest(file: &str, end: u64, hot: bool) -> Response {
    // The digest is for the chunk before gzip.
    let chunk = json!({
        "fromBlock": format!("0x{START:x}"),
        "toBlock": format!("0x{end:x}"),
        "file": file,
        "size": "0x0",
        "digest": { "type": "sha256", "data": format!("0x{:x}", Sha256::digest(b"")) },
    });
    let (chunks, hot_head) = if hot {
        (vec![], Some(chunk))
    } else {
        (vec![chunk], None)
    };
    let body = json!({
        "availableProtocols": {
            "tornado-cash-11155111-eth-0.1": {
                "protocol": "tornado-cash",
                "chainId": "0xaa36a7",
                "trackedAddresses": [],
                "trackedEventTopics": [],
                "chunks": chunks,
                "hotHead": hot_head,
            }
        }
    })
    .to_string()
    .into_bytes();
    ("/index.json", "200 OK", body)
}

fn missing(path: &'static str) -> Response {
    (path, "404 Not Found", vec![])
}

fn serve(responses: Vec<Response>) -> (SagaSyncer, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        for (path, status, body) in responses {
            let deadline = Instant::now() + Duration::from_secs(5);
            let mut socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(err)
                        if err.kind() == ErrorKind::WouldBlock && Instant::now() < deadline =>
                    {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(err) => panic!("expected request for {path}: {err}"),
                }
            };
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut lines = BufReader::new(&mut socket).lines();
            let request = lines.next().unwrap().unwrap();
            assert_eq!(request.split_whitespace().nth(1), Some(path));
            for line in lines {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            write!(
                socket,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            socket.write_all(&body).unwrap();
        }
    });
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    (SagaSyncer::with_client(client, &url), server)
}

#[tokio::test]
async fn refreshes_manifest_after_a_hot_chunk_rotates() {
    let empty_chunk = GzEncoder::new(Vec::new(), Compression::default())
        .finish()
        .unwrap();
    let (syncer, server) = serve(vec![
        manifest("old.hot.gz", START + 10, true),
        missing("/old.hot.gz"),
        manifest("sealed.gz", START + 20, false),
        ("/sealed.gz", "200 OK", empty_chunk),
    ]);

    let snapshots = syncer
        .with_hot_chunk_retry()
        .sync_range(&[POOL], START, START + 30)
        .await
        .unwrap();
    assert_eq!(snapshots[0].range(), START..START + 20);
    assert_eq!(snapshots[0].events(), []);
    server.join().unwrap();
}

#[tokio::test]
async fn leaves_hot_chunk_retries_disabled_by_default_and_never_retries_a_sealed_chunk() {
    for hot in [true, false] {
        let (syncer, server) = serve(vec![
            manifest("missing.gz", START + 10, hot),
            missing("/missing.gz"),
        ]);
        let syncer = if hot {
            syncer
        } else {
            syncer.with_hot_chunk_retry()
        };

        let error = syncer
            .sync_range(&[POOL], START, START + 30)
            .await
            .unwrap_err();
        assert!(error.to_string().contains("404 Not Found"));
        server.join().unwrap();
    }
}

#[tokio::test]
async fn refreshes_the_manifest_at_most_once() {
    let (syncer, server) = serve(vec![
        manifest("old.hot.gz", START + 10, true),
        missing("/old.hot.gz"),
        manifest("new.hot.gz", START + 20, true),
        missing("/new.hot.gz"),
    ]);

    let error = syncer
        .with_hot_chunk_retry()
        .sync_range(&[POOL], START, START + 30)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("404 Not Found"));
    server.join().unwrap();
}
