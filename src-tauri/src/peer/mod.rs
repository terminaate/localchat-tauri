pub mod commands;
pub mod events;
pub mod proto;
pub mod state;

use std::fmt::Debug;

use anyhow::Context;
use iroh::{Endpoint, EndpointId, endpoint::presets, protocol::Router};
use iroh_mdns_address_lookup::{DiscoveryEvent, MdnsAddressLookup};
use n0_future::StreamExt;
use tauri::{
    AppHandle,
    async_runtime::{self, JoinHandle},
};
use tauri_specta::Event;

use crate::peer::{
    events::{NewMessageEvent, PeerConnectedEvent, PeerDisconnectedEvent},
    proto::{ChatProtoEvent, ChatProtocol},
};

#[derive(Debug)]
pub struct Peer {
    endpoint: Endpoint,
    router: Router,
    pub chat: ChatProtocol,
    chat_events_task: Option<JoinHandle<()>>,
    mdns: MdnsAddressLookup,
    discovery_task: Option<JoinHandle<()>>,
    handle: AppHandle,
}

impl Peer {
    pub async fn new(handle: AppHandle) -> anyhow::Result<Self> {
        let endpoint = Endpoint::builder(presets::N0DisableRelay)
            .bind()
            .await
            .context("failed to bind endpoint")?;

        let my_id = endpoint.id();

        NewMessageEvent {
            text: my_id.fmt_short().to_string(),
            from: "system".to_string(),
        }
        .emit(&handle)
        .ok();

        println!("Binded endpoint to {my_id}");

        let mdns = MdnsAddressLookup::builder()
            .build(my_id)
            .context("failed to build mDNS lookup")?;
        endpoint
            .address_lookup()
            .context("endpoint has no address lookup")?
            .add(mdns.clone());

        let chat = ChatProtocol::new(endpoint.clone());

        let router = Router::builder(endpoint.clone())
            .accept(proto::ALPN, chat.clone())
            .spawn();

        Ok(Self {
            endpoint,
            chat,
            chat_events_task: None,
            mdns,
            router,
            handle,
            discovery_task: None,
        })
    }

    async fn run(&mut self) -> anyhow::Result<()> {
        let my_id = self.endpoint.id();

        let discovery_chat = self.chat.clone();
        let mut mdns_events = self.mdns.subscribe().await;

        // Maybe move the whole discovery thing into protocol?
        let discovery_handler = async move {
            while let Some(event) = mdns_events.next().await {
                match event {
                    DiscoveryEvent::Discovered { endpoint_info, .. } => {
                        let peer_id = endpoint_info.endpoint_id;

                        if peer_id == my_id {
                            continue;
                        }

                        if my_id < peer_id {
                            let addr = endpoint_info.into_endpoint_addr();
                            let chat = discovery_chat.clone();

                            async_runtime::spawn(async move {
                                if let Err(err) = chat.connect(addr).await {
                                    eprintln!("[mdns connect err] {peer_id}: {err}");
                                }
                            });
                        }
                    }
                    _ => {}
                }
            }
        };

        self.discovery_task = Some(async_runtime::spawn(discovery_handler));

        let mut chat_events = self.chat.subscribe();
        let chat_handle = self.handle.clone();

        let chat_handler = async move {
            while let Ok(event) = chat_events.recv().await {
                match event {
                    ChatProtoEvent::NewMessage { peer_id, text } => {
                        NewMessageEvent {
                            from: peer_id.fmt_short().to_string(),
                            text,
                        }
                        .emit(&chat_handle)
                        .ok();
                    }
                    ChatProtoEvent::PeerConnected { peer_id, direction } => {
                        PeerConnectedEvent {
                            direction,
                            peer_id: peer_id.to_string(),
                        }
                        .emit(&chat_handle)
                        .ok();
                    }
                    ChatProtoEvent::PeerDisconnected { peer_id } => {
                        PeerDisconnectedEvent {
                            peer_id: peer_id.to_string(),
                        }
                        .emit(&chat_handle)
                        .ok();
                    }
                }
            }
        };

        self.chat_events_task = Some(async_runtime::spawn(chat_handler));

        Ok(())
    }

    fn get_formatted_id(&self) -> String {
        self.endpoint.id().fmt_short().to_string()
    }

    pub async fn send_message(&self, text: String) {
        self.chat.broadcast(&text).await;

        NewMessageEvent {
            text,
            from: self.get_formatted_id(),
        }
        .emit(&self.handle)
        .ok();
    }

    pub async fn send_direct_message(&self, peer_id: EndpointId, text: String) {
        if self.chat.send(peer_id, &text).await.is_err() {
            eprintln!("Couldn't send message for peer {peer_id}");
        }

        NewMessageEvent {
            text,
            from: self.get_formatted_id(),
        }
        .emit(&self.handle)
        .ok();
    }

    // DO NOT USE OUTSIDE OF lib.rs shutdown event!!!
    pub async fn shutdown(&mut self) -> anyhow::Result<()> {
        if let Some(task) = self.discovery_task.take() {
            task.abort();
        }

        if let Some(task) = self.chat_events_task.take() {
            task.abort();
        }

        self.router.shutdown().await?;

        Ok(())
    }
}
