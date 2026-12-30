use std::{str::FromStr, sync::Arc};

use iroh::EndpointId;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager, State, ipc::Channel};
use tokio::sync::Mutex;

use crate::peer::{Peer, state::PeerState};

#[derive(Clone, Serialize, Deserialize, Type)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "event",
    content = "data"
)]
pub enum StartPeerProgress {
    BindingEndpoint,
    BindedEndpoint,
    Starting,
    Started,
}

#[tauri::command]
pub async fn start_peer(handle: AppHandle, on_event: Channel<StartPeerProgress>) {
    on_event.send(StartPeerProgress::BindingEndpoint).ok();

    let Ok(peer) = Peer::new(handle.clone()).await else {
        return;
    };
    let peer = Arc::new(Mutex::new(peer));

    on_event.send(StartPeerProgress::BindedEndpoint).ok();

    handle.manage(PeerState(peer.clone()));

    on_event.send(StartPeerProgress::Starting).ok();

    {
        let mut guard = peer.lock().await;
        guard.run().await.ok();
    }

    on_event.send(StartPeerProgress::Started).ok();
}

#[tauri::command]
pub async fn send_message(state: State<'_, PeerState>, text: String) -> Result<(), ()> {
    let peer = { state.0.lock().await };

    peer.send_message(text).await;

    Ok(())
}

#[tauri::command]
pub async fn send_direct_message(
    state: State<'_, PeerState>,
    peer_id: &str,
    text: String,
) -> Result<(), String> {
    let peer = { state.0.lock().await };

    let Ok(peer_id) = EndpointId::from_str(peer_id) else {
        return Err("Couldn't transform string to EndpointId".to_string());
    };

    peer.send_direct_message(peer_id, text).await;

    Ok(())
}
