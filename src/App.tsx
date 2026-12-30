import { useCallback, useEffect, useRef, useState } from "react";
import { Chat } from "./components/chat/chat";
import { PeerLoadingScreen, PeerStage } from "./components/loading/loading";
import { commands, StartPeerProgress } from "./bindings";
import { Channel } from "@tauri-apps/api/core";

export const App = () => {
  const [stage, setStage] = useState<PeerStage>("initializing");
  const [started, setStarted] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const runIdRef = useRef(0);

  const start = useCallback(async () => {
    const runId = ++runIdRef.current;
    setError(null);
    setStarted(false);
    setStage("initializing");

    const onEvent = new Channel<StartPeerProgress>();
    onEvent.onmessage = (ev) => {
      if (runIdRef.current !== runId) return;
      setStage(ev.event);
      if (ev.event === "started") {
        setStarted(true);
      }
    };

    try {
      await commands.startPeer(onEvent);
    } catch (err) {
      if (runIdRef.current !== runId) return;
      setError(err instanceof Error ? err.message : String(err));
    }
  }, []);

  useEffect(() => {
    void start();
    return () => {
      runIdRef.current += 1;
    };
  }, [start, attempt]);

  if (!started) {
    return (
      <PeerLoadingScreen
        stage={stage}
        error={error}
        onRetry={() => setAttempt((n) => n + 1)}
      />
    );
  }

  return <Chat />;
};
