import { Infinity as InfinityIcon, Repeat, Repeat1, Shuffle, type LucideIcon } from "lucide-react";
import { player } from "../../audio";
import { Button, type ButtonProps } from "../../ui/button";
import { Spinner } from "../../ui/spinner";
import { cn } from "../../ui/utils";
import { usePlayerSelector } from "./player-hooks";

const NEXT_REPEAT = { off: "all", all: "one", one: "off" } as const;

export function ToggleButton({
  label,
  pressed,
  icon: Icon,
  busy = false,
  ...props
}: Omit<ButtonProps, "children"> & {
  label: string;
  pressed: boolean;
  icon: LucideIcon;
  busy?: boolean;
}) {
  return (
    <Button
      variant="ghost"
      size="icon"
      aria-label={label}
      title={label}
      aria-pressed={pressed}
      {...props}
      className={cn(
        "text-foreground/75 hover:text-foreground aria-pressed:bg-foreground/15 aria-pressed:text-foreground",
        props.className,
      )}
    >
      {busy ? <Spinner /> : <Icon />}
    </Button>
  );
}

export function ShuffleButton() {
  const shuffle = usePlayerSelector((state) => state.shuffle);
  return (
    <ToggleButton
      data-testid="player-shuffle"
      label="Shuffle"
      pressed={shuffle}
      icon={Shuffle}
      onClick={() => player.setShuffle(!shuffle)}
    />
  );
}

export function RepeatButton() {
  const repeat = usePlayerSelector((state) => state.repeat);
  return (
    <ToggleButton
      data-testid="player-repeat"
      label={`Repeat: ${repeat}`}
      pressed={repeat !== "off"}
      icon={repeat === "one" ? Repeat1 : Repeat}
      onClick={() => player.setRepeat(NEXT_REPEAT[repeat])}
    />
  );
}

export function EternalButton() {
  const enabled = usePlayerSelector((state) => state.eternal.enabled);
  const status = usePlayerSelector((state) => state.eternal.status);
  const disabled = usePlayerSelector((state) => state.trackId === null);
  return (
    <ToggleButton
      data-testid="player-eternal"
      label="Eternal mode"
      pressed={enabled}
      icon={InfinityIcon}
      busy={status === "loading" || status === "analysing"}
      disabled={disabled}
      onClick={() => player.setEternal(!enabled)}
    />
  );
}
