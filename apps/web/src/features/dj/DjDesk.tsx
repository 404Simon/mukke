import { useEffect, useState } from "react";
import { crossfaderPosition, player, type DjReading, type Knob, type Side } from "../../audio";
import { useTrack } from "../../data/store";
import { Button } from "../../ui/button";
import { Slider } from "../../ui/slider";
import { cn } from "../../ui/utils";
import { usePlayerSelector } from "../player/player-hooks";
import { KNOB_WORDS } from "./words";

const REFRESH_MS = 100;
const CENTRE_SNAP = 0.06;
const KNOB_NAMES = Object.keys(KNOB_WORDS) as (keyof typeof KNOB_WORDS)[];

function useReading(): DjReading {
  const [reading, setReading] = useState(() => player.dj.read());
  useEffect(() => {
    const timer = window.setInterval(() => setReading(player.dj.read()), REFRESH_MS);
    return () => window.clearInterval(timer);
  }, []);
  return reading;
}

function Deck({ side, title, knobs }: { side: Side; title: string; knobs: Record<Knob, number> | undefined }) {
  return (
    <fieldset disabled={knobs === undefined} className="min-w-0 rounded-lg bg-foreground/6 p-3 disabled:opacity-50">
      <legend className="sr-only">{title}</legend>
      <p className={cn("mb-2 truncate text-sm font-semibold", side === "to" && "text-tint")}>{title}</p>
      {KNOB_NAMES.map((knob) => {
        const { name, min } = KNOB_WORDS[knob];
        return (
          <label key={knob} className="grid grid-cols-[3.75rem_minmax(0,1fr)] items-center gap-2 text-sm">
            {name}
            <Slider
              aria-label={`${name}, ${title}`}
              min={min}
              max={1}
              step={0.01}
              disabled={knobs === undefined}
              value={knobs?.[knob] ?? 0}
              onValueChange={(value) =>
                player.dj.turn(side, knob, Math.abs(value) < CENTRE_SNAP ? 0 : value)
              }
            />
          </label>
        );
      })}
    </fieldset>
  );
}

export function DjDesk({ from, to }: { from: string; to: string | null }) {
  const held = usePlayerSelector((state) => state.dj.held);
  const reading = useReading();
  const leaving = useTrack(from)?.title ?? "This song";
  const entering = useTrack(to ?? "")?.title ?? "Next song";
  const crossfader = crossfaderPosition(reading.from?.knobs.level ?? 1, reading.to?.knobs.level ?? 0);
  return (
    <div data-testid="dj-desk" className="flex flex-col gap-3">
      <div>
        <div className="flex justify-between gap-4 text-sm font-semibold">
          <span className="truncate">{leaving}</span>
          <span className="truncate text-tint">{entering}</span>
        </div>
        <Slider
          aria-label="Crossfader"
          min={0}
          max={1}
          step={0.01}
          disabled={to === null}
          value={reading.to === null ? 0 : crossfader}
          onValueChange={(value) => player.dj.crossfade(value)}
        />
        <p className="text-sm text-muted-foreground">
          {reading.to === null
            ? "Slide to the right to bring in the next song on the beat."
            : "Slide all the way to the right to finish the mix."}
        </p>
      </div>
      <div className="grid gap-3 @md:grid-cols-2">
        <Deck side="from" title={leaving} knobs={reading.from?.knobs} />
        <Deck side="to" title={entering} knobs={reading.to?.knobs} />
      </div>
      {held && (
        <Button variant="outline" className="self-start" onClick={() => player.dj.release()}>
          Let the auto DJ take over
        </Button>
      )}
    </div>
  );
}
