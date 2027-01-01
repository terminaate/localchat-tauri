import { SubmitEvent, useEffect, useRef, useState } from "react";
import { Button, Card, Divider, TextField, TopAppBar } from "material/react";
import styles from "./chat.module.css";
import { useSnapshot } from "valtio";
import { chatStore } from "../../store/chat";
import { commands } from "../../bindings";

export const Messages = () => {
  const chatSnapshot = useSnapshot(chatStore);
  const bottomRef = useRef<HTMLDivElement | null>(null);

  const messages = chatSnapshot.messages;

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages.length]);

  return (
    <div className={styles.messageList} aria-live="polite">
      <Divider />
      {messages.map((msg) => (
        <div key={msg.id} className={`${styles.row}`}>
          <Card className={styles.bubble}>
            <div className={styles.meta}>
              <span>{msg.from}</span>
              <span>
                {msg.timestamp.toLocaleTimeString([], {
                  hour: "2-digit",
                  minute: "2-digit",
                })}
              </span>
            </div>
            <p className={styles.body}>{msg.text}</p>
          </Card>
        </div>
      ))}
      <div ref={bottomRef} />
    </div>
  );
};

export const MessageInput = () => {
  const [draft, setDraft] = useState("");

  const handleSend = (event: SubmitEvent) => {
    event.preventDefault();
    const trimmed = draft.trim();
    if (!trimmed) {
      return;
    }

    if (trimmed.startsWith("/direct")) {
      const [, peerId, message] = trimmed.split(" ");

      commands.sendDirectMessage(peerId, message);
    } else {
      commands.sendMessage(trimmed);
    }

    setDraft("");
  };

  return (
    <form className={styles.composer} onSubmit={handleSend}>
      <TextField
        className={styles.input}
        label="Message"
        value={draft}
        onInput={(e) => {
          setDraft(e.detail.value);
        }}
      />
      <Button type="submit" disabled={!draft.trim()}>
        Send
      </Button>
    </form>
  );
};

export const Chat = () => {
  const chatSnapshot = useSnapshot(chatStore);

  return (
    <div className={styles.shell}>
      <TopAppBar className={styles.topBar}>
        <div>
          <div className={styles.roomTitle}># LOCAL CHAT</div>
          <div className={styles.roomMeta}>{chatSnapshot.online} active</div>
        </div>
      </TopAppBar>

      <Messages />

      <MessageInput />
    </div>
  );
};
