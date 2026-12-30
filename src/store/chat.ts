import { emit, type Event, listen } from "@tauri-apps/api/event";
import { uid } from "radash";
import { proxy } from "valtio";
import { events } from "../bindings";

type Message = {
  id: string;
  from: string;
  text: string;
  timestamp: Date;
};

type ChatStore = {
  messages: Message[];
  online: number;
};

export const chatStore = proxy<ChatStore>({
  messages: [],
  online: 1,
  // selfId: null,
});

events.newMessageEvent.listen((event) => {
  chatStore.messages.push({
    ...event.payload,
    id: uid(4),
    timestamp: new Date(),
  });
});

events.peerConnectedEvent.listen((event) => {
  chatStore.online++;

  const { peerId, direction } = event.payload;

  chatStore.messages.push({
    from: "system",
    text:
      direction === "Outgoing"
        ? `Connected to peer ${peerId}`
        : `Peer ${peerId} connected to us`,
    id: uid(4),
    timestamp: new Date(),
  });
});

events.peerDisconnectedEvent.listen((event) => {
  chatStore.online--;

  chatStore.messages.push({
    from: "system",
    text: `Peer disconnected: ${event.payload.peerId}`,
    id: uid(4),
    timestamp: new Date(),
  });
});
