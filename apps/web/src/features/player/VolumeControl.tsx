import { Volume1, Volume2, VolumeX } from "lucide-react";
import { useRef } from "react";
import { player } from "../../audio";
import { Button } from "../../ui/button";
import { Slider } from "../../ui/slider";
import { cn } from "../../ui/utils";
import { usePlayerSelector } from "./player-hooks";

const LOUD = 0.5;

export function VolumeControl({ className }: { className?: string }) {
  const volume = usePlayerSelector((state) => state.volume);
  const audibleRef = useRef(1);
  if (volume > 0) audibleRef.current = volume;
  const Icon = volume === 0 ? VolumeX : volume < LOUD ? Volume1 : Volume2;
  return (
    <div className={cn("flex items-center", className)}>
      <Button
        variant="ghost"
        size="icon"
        aria-label={volume === 0 ? "Unmute" : "Mute"}
        className="text-foreground/75 hover:text-foreground"
        onClick={() => player.setVolume(volume === 0 ? audibleRef.current : 0)}
      >
        <Icon />
      </Button>
      <Slider
        className="w-24"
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
