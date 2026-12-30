use serde::{Deserialize, Serialize};
use specta::Type;

use crate::peer::proto::ConnectionDirection;

#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct NewMessageEvent {
    pub from: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
pub struct PeerConnectedEvent {
    pub peer_id: String,
    pub direction: ConnectionDirection,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
pub struct PeerDisconnectedEvent {
    pub peer_id: String,
}
