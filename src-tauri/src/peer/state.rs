use crate::peer::Peer;
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Clone, Debug)]
pub struct PeerState(pub Arc<Mutex<Peer>>);
