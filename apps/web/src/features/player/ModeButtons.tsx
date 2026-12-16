import { Infinity as InfinityIcon, Repeat, Repeat1, Shuffle } from "lucide-react";
import { player } from "../../audio";
import { Button } from "../../ui/button";
import { cn } from "../../ui/utils";
import { usePlayerSelector } from "./player-hooks";

const NEXT_REPEAT = { off: "all", all: "one", one: "off" } as const;

export function ShuffleButton() {
  const shuffle = usePlayerSelector((state) => state.shuffle);
  return (
    <Button
      variant="ghost"
      size="icon"
      data-testid="player-shuffle"
      aria-label="Shuffle"
      title="Shuffle"
      aria-pressed={shuffle}
      className={cn("text-muted-foreground", shuffle && "text-primary")}
      onClick={() => player.setShuffle(!shuffle)}
    >
      <Shuffle className="size-4" />
    </Button>
  );
}

export function RepeatButton() {
  const repeat = usePlayerSelector((state) => state.repeat);
  return (
    <Button
      variant="ghost"
      size="icon"
      data-testid="player-repeat"
      aria-label={`Repeat: ${repeat}`}
      title={`Repeat: ${repeat}`}
      aria-pressed={repeat !== "off"}
      className={cn("text-muted-foreground", repeat !== "off" && "text-primary")}
      onClick={() => player.setRepeat(NEXT_REPEAT[repeat])}
    >
      {repeat === "one" ? <Repeat1 className="size-4" /> : <Repeat className="size-4" />}
    </Button>
  );
}

export function EternalButton() {
  const eternalEnabled = usePlayerSelector((state) => state.eternal.enabled);
  const eternalStatus = usePlayerSelector((state) => state.eternal.status);
  const trackId = usePlayerSelector((state) => state.trackId);
  const eternalBusy = eternalStatus === "loading" || eternalStatus === "analysing";
  return (
    <Button
      variant="ghost"
      size="icon"
      data-testid="player-eternal"
      aria-label="Eternal mode"
      title={eternalEnabled ? `Eternal mode (${eternalStatus})` : "Eternal mode"}
      aria-pressed={eternalEnabled}
      disabled={trackId === null}
      className={cn("text-muted-foreground", eternalEnabled && "text-primary")}
      onClick={() => player.setEternal(!eternalEnabled)}
    >
      {eternalBusy ? (
        <span className="size-4 animate-spin rounded-full border-2 border-current border-t-transparent" />
      ) : (
        <InfinityIcon className="size-4" />
      )}
    </Button>
  );
}

export function ModeButtons({ showEternal = true }: { showEternal?: boolean }) {
  return (
    <div className="flex items-center gap-0.5">
      <ShuffleButton />
      <RepeatButton />
      {showEternal && <EternalButton />}
    </div>
  );
}
