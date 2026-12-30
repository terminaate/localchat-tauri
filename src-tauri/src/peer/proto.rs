use std::{
    collections::HashMap,
    sync::Arc,
    sync::atomic::{AtomicU64, Ordering},
};

use anyhow::{Result, bail};
use iroh::{
    Endpoint, EndpointAddr, EndpointId,
    endpoint::{Connection, RecvStream, SendStream},
    protocol::{AcceptError, ProtocolHandler},
};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::async_runtime;
use tokio::sync::{Mutex, broadcast, mpsc};

pub const ALPN: &[u8] = b"localchat/0";
const MAX_FRAME_BYTES: usize = 64 * 1024;
const EVENT_CHANNEL_CAP: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum ConnectionDirection {
    Outgoing,
    Incoming,
}

#[derive(Debug, Clone)]
pub enum ChatProtoEvent {
    PeerConnected {
        peer_id: EndpointId,
        direction: ConnectionDirection,
    },
    PeerDisconnected {
        peer_id: EndpointId,
    },
    NewMessage {
        peer_id: EndpointId,
        text: String,
    },
}

#[derive(Debug, Clone)]
struct PeerSession {
    gen_id: u64,
    conn: Connection,
    tx: mpsc::Sender<Vec<u8>>,
}

#[derive(Debug, Clone)]
pub struct ChatProtocol {
    endpoint: Endpoint,
    peers: Arc<Mutex<HashMap<EndpointId, PeerSession>>>,
    next_gen: Arc<AtomicU64>,
    events: broadcast::Sender<ChatProtoEvent>,
}

impl ChatProtocol {
    pub fn new(endpoint: Endpoint) -> Self {
        let (events, _) = broadcast::channel(EVENT_CHANNEL_CAP);

        Self {
            endpoint,
            peers: Arc::new(Mutex::new(HashMap::new())),
            next_gen: Arc::new(AtomicU64::new(1)),
            events,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ChatProtoEvent> {
        self.events.subscribe()
    }

    fn emit(&self, event: ChatProtoEvent) {
        // Ignore RecvError when no external listener is attached yet.
        let _ = self.events.send(event);
    }

    pub async fn connect(&self, addr: EndpointAddr) -> Result<()> {
        let remote_id = addr.id;
        if remote_id == self.endpoint.id() {
            return Ok(());
        }

        if self.peers.lock().await.contains_key(&remote_id) {
            return Ok(());
        }

        let conn = self.endpoint.connect(addr, ALPN).await?;
        let (mut send, recv) = conn.open_bi().await?;

        // Waking up quic stream since they are lazy mfs - https://docs.iroh.computer/protocols/writing-a-protocol#general-guidance
        send.write_all(&[0u8; 1]).await?;

        self.register_and_run(remote_id, ConnectionDirection::Outgoing, conn, send, recv)
            .await;
        Ok(())
    }

    pub async fn send(&self, peer_id: EndpointId, text: &str) -> Result<()> {
        let tx = {
            let peers = self.peers.lock().await;
            peers.get(&peer_id).map(|p| p.tx.clone())
        };
        let Some(tx) = tx else {
            bail!("peer {peer_id} is not connected");
        };
        tx.send(text.as_bytes().to_vec())
            .await
            .map_err(|_| anyhow::anyhow!("peer writer task closed"))
    }

    pub async fn broadcast(&self, text: &str) {
        let targets: Vec<(EndpointId, mpsc::Sender<Vec<u8>>)> = {
            let peers = self.peers.lock().await;
            peers
                .iter()
                .map(|(id, session)| (*id, session.tx.clone()))
                .collect()
        };

        for (peer_id, tx) in targets {
            let result = tx.send(text.as_bytes().to_vec()).await;

            if result.is_err() {
                eprintln!("[warn] writer closed for {peer_id} {result:#?}");
            }
        }
    }

    async fn register_and_run(
        &self,
        remote_id: EndpointId,
        dir: ConnectionDirection,
        conn: Connection,
        send: SendStream,
        recv: RecvStream,
    ) {
        let gen_id = self.next_gen.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel::<Vec<u8>>(64);

        {
            let mut peers = self.peers.lock().await;
            peers.insert(
                remote_id,
                PeerSession {
                    gen_id,
                    conn: conn.clone(),
                    tx,
                },
            );
        }

        self.emit(ChatProtoEvent::PeerConnected {
            peer_id: remote_id,
            direction: dir,
        });

        let writer = async_runtime::spawn(writer_loop(send, rx));
        let _ = reader_loop(remote_id, recv, self.events.clone()).await;
        writer.abort();

        // Wait for QUIC close so a stale session never evicts a newer reconnect.
        conn.closed().await;

        let mut peers = self.peers.lock().await;
        if peers.get(&remote_id).is_some_and(|p| p.gen_id == gen_id) {
            peers.remove(&remote_id);

            self.emit(ChatProtoEvent::PeerDisconnected { peer_id: remote_id });
        }
    }
}

impl ProtocolHandler for ChatProtocol {
    async fn accept(&self, connection: Connection) -> Result<(), AcceptError> {
        let remote_id = connection.remote_id();
        let (send, mut recv) = connection
            .accept_bi()
            .await
            .map_err(AcceptError::from_err)?;

        // Reading wake up payload
        let mut wake = [0u8; 1];
        recv.read_exact(&mut wake)
            .await
            .map_err(AcceptError::from_err)?;

        self.register_and_run(
            remote_id,
            ConnectionDirection::Incoming,
            connection,
            send,
            recv,
        )
        .await;
        Ok(())
    }
}

async fn writer_loop(mut send: SendStream, mut rx: mpsc::Receiver<Vec<u8>>) {
    while let Some(payload) = rx.recv().await {
        if payload.len() > MAX_FRAME_BYTES {
            eprintln!(
                "[warn] dropping oversized message ({} bytes)",
                payload.len()
            );
            continue;
        }
        let len = (payload.len() as u32).to_be_bytes();
        if send.write_all(&len).await.is_err() || send.write_all(&payload).await.is_err() {
            break;
        }
    }
    let _ = send.finish();
}

async fn reader_loop(
    remote_id: EndpointId,
    mut recv: RecvStream,
    events: broadcast::Sender<ChatProtoEvent>,
) -> Result<()> {
    loop {
        let mut len_buf = [0u8; 4];
        match recv.read_exact(&mut len_buf).await {
            Ok(()) => {}
            Err(iroh::endpoint::ReadExactError::FinishedEarly(_)) => break,
            Err(e) => return Err(e.into()),
        }

        let len = u32::from_be_bytes(len_buf) as usize;
        if len > MAX_FRAME_BYTES {
            bail!("frame too large from {remote_id}: {len} bytes");
        }

        let mut payload = vec![0u8; len];
        recv.read_exact(&mut payload).await?;
        let text = String::from_utf8_lossy(&payload).into_owned();

        let _ = events.send(ChatProtoEvent::NewMessage {
            peer_id: remote_id,
            text,
        });
    }
    Ok(())
}
