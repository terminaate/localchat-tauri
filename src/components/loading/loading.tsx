import { Button, LoadingIndicator } from "material/react";
import styles from "./loading.module.css";
import type { StartPeerProgress } from "../../bindings";

export type PeerStage = StartPeerProgress["event"] | "initializing";

const STAGE_COPY: Record<PeerStage, string> = {
  initializing: "Preparing peer...",
  bindingEndpoint: "Binding endpoint...",
  bindedEndpoint: "Endpoint bound...",
  starting: "Starting peer...",
  started: "Peer started.",
};

type PeerLoadingScreenProps = {
  stage: PeerStage;
  error: string | null;
  onRetry: () => void;
};

export const PeerLoadingScreen = ({
  stage,
  error,
  onRetry,
}: PeerLoadingScreenProps) => {
  return (
    <main className={styles.screen} aria-busy={!error}>
      {error ? (
        <div className={styles.errorBox} role="alert">
          <p className={styles.errorMessage}>{error}</p>
          <Button onClick={onRetry}>Retry</Button>
        </div>
      ) : (
        <>
          <LoadingIndicator />
          <p className={styles.stageText}>{STAGE_COPY[stage]}</p>
        </>
      )}
    </main>
  );
};
