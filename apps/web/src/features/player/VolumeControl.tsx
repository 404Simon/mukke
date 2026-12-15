import { Volume2 } from "lucide-react";
import { player } from "../../audio";
import { Slider } from "../../ui/slider";
import { cn } from "../../ui/utils";
import { usePlayerSelector } from "./player-hooks";

export function VolumeControl({
  className,
  sliderClassName = "w-20",
}: {
  className?: string;
  sliderClassName?: string;
}) {
  const volume = usePlayerSelector((state) => state.volume);
  return (
    <div className={cn("flex items-center gap-1.5", className)}>
      <Volume2 className="size-4 shrink-0 text-muted-foreground" aria-hidden="true" />
      <Slider
        className={sliderClassName}
        min={0}
        max={1}
        step={0.01}
        value={volume}
        onValueChange={(next) => player.setVolume(next)}
        aria-label="Volume"
      />
    </div>
  );
}
