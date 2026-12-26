import { Disc3, Repeat1, Shuffle, Zap } from "lucide-react";
import { useRef, useState, type ReactNode } from "react";
import { player, type DjState, type Length, type Play, type Style } from "../../audio";
import { useTrack } from "../../data/store";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Switch } from "../../ui/switch";
import { pillClass } from "../../ui/tabs";
import { toast } from "../../ui/toast";
import { ArtistNames } from "../playlists/Artists";
import { Cover } from "../playlists/Cover";
import { usePlayerSelector } from "../player/player-hooks";
import { usePositionPaint } from "../player/position-paint";
import { useDjAvailable, useDjDevice } from "./availability";
import { DjDesk } from "./DjDesk";
import { MixTimeline } from "./MixTimeline";
import { pickAnother } from "./queue";
import { headline, LENGTH_WORDS, PLAY_WORDS, reasonSentence, STYLE_WORDS } from "./words";

const EXPLANATIONS: Partial<Record<DjState["status"], string>> = {
  idle: "Add a song to the queue and the auto DJ mixes into it.",
  preparing: "Finding the best moment to change songs.",
  fetching: "The mix starts as soon as it is loaded.",
  unavailable: "Very long tracks play to the end without a mix.",
};

function Headline() {
  const dj = usePlayerSelector((state) => state.dj);
  const playing = usePlayerSelector((state) => state.playing);
  const ref = useRef<HTMLParagraphElement | null>(null);
  usePositionPaint(
    playing,
    () => {
      const text = headline(dj, player.dj.read().elapsed);
      if (ref.current !== null && ref.current.textContent !== text) ref.current.textContent = text;
    },
    [dj],
  );
  return <p ref={ref} data-testid="dj-headline" className="poster tabular text-4xl" />;
}

function Song({ trackId, label }: { trackId: string | null; label: string }) {
  const track = useTrack(trackId ?? "");
  if (track === undefined) return <div />;
  return (
    <div className="flex min-w-0 items-center gap-3">
      <Cover artworkId={track.artworkId} alt={track.title} className="size-12" />
      <div className="min-w-0">
        <p className="text-sm text-muted-foreground">{label}</p>
        <p className="truncate font-medium">{track.title}</p>
        <p className="truncate text-sm text-muted-foreground">
          <ArtistNames ids={track.artistIds} />
        </p>
      </div>
    </div>
  );
}

function Choices<T extends string | null>({
  label,
  options,
  value,
  onChoose,
}: {
  label: string;
  options: readonly { value: T; name: string }[];
  value: T;
  onChoose: (value: T) => void;
}) {
  return (
    <div role="group" aria-label={label}>
      <p className="mb-2 text-sm font-semibold">{label}</p>
      <div className="flex flex-wrap gap-1.5">
        {options.map((option) => (
          <button
            key={option.value}
            type="button"
            aria-pressed={option.value === value}
            className={pillClass}
            onClick={() => onChoose(option.value)}
          >
            {option.name}
          </button>
        ))}
      </div>
    </div>
  );
}

function skipToAnother(): void {
  pickAnother()
    .then((found) => {
      if (!found) toast({ title: "No other song fits", description: "Add more songs to the queue." });
    })
    .catch(() => toast({ title: "Couldn't pick another song" }));
}

function extendSong(): void {
  toast(
    player.dj.keepGoing()
      ? { title: "This song plays a little longer" }
      : { title: "No good place left to extend this song" },
  );
}

function Actions({ dj }: { dj: DjState }) {
  const waiting = dj.status === "ready" || dj.status === "preparing";
  return (
    <div className="flex flex-wrap gap-2">
      <Button variant="secondary" data-testid="dj-mix-now" disabled={!waiting} onClick={() => player.dj.mixNow()}>
        <Zap />
        Mix now
      </Button>
      <Button variant="outline" disabled={!waiting} onClick={skipToAnother}>
        <Shuffle />
        Different song
      </Button>
      <Button variant="outline" disabled={!waiting || !dj.extendable} onClick={extendSong}>
        <Repeat1 />
        Keep it going
      </Button>
    </div>
  );
}

const LENGTHS = (Object.keys(LENGTH_WORDS) as Length[]).map((value) => ({ value, name: LENGTH_WORDS[value] }));
const PLAYS = (Object.keys(PLAY_WORDS) as Play[]).map((value) => ({ value, name: PLAY_WORDS[value] }));

function Mix({ dj }: { dj: DjState }) {
  const [manual, setManual] = useState(false);
  const { transition, from, to, status, held } = dj;
  const styles: { value: Style | null; name: string }[] = [
    { value: null, name: "DJ's choice" },
    ...(transition?.available ?? []).map((value) => ({ value, name: STYLE_WORDS[value].name })),
  ];
  const sentence = transition === null ? null : reasonSentence(transition);
  return (
    <>
      <div className="flex flex-col gap-1">
        <Headline />
        {held ? (
          <p className="text-muted-foreground">Hand back whenever you like and the auto DJ carries on.</p>
        ) : transition === null ? (
          <p className="text-muted-foreground">{EXPLANATIONS[status]}</p>
        ) : (
          <p data-testid="dj-style">
            <span className="font-semibold">{STYLE_WORDS[transition.look.style].name}.</span>{" "}
            {STYLE_WORDS[transition.look.style].description}{" "}
            <span className="text-muted-foreground">{sentence}</span>
          </p>
        )}
      </div>
      {to !== null && (
        <div className="grid gap-3 @md:grid-cols-2">
          <Song trackId={from} label={status === "mixing" ? "Going out" : "Playing"} />
          <Song trackId={to} label={status === "mixing" ? "Coming in" : "Up next"} />
        </div>
      )}
      {transition !== null && from !== null && to !== null && (
        <MixTimeline transition={transition} from={from} to={to} />
      )}
      <Actions dj={dj} />
      {transition !== null && status !== "mixing" && (
        <>
          <Choices
            label="How should the next mix sound?"
            options={styles}
            value={dj.style}
            onChoose={(style) => player.dj.choose({ style })}
          />
          <Choices
            label="How much of each song should play?"
            options={PLAYS}
            value={dj.play}
            onChoose={(play) => player.dj.choose({ play })}
          />
          <Choices
            label="How long should mixes be?"
            options={LENGTHS}
            value={dj.length}
            onChoose={(length) => player.dj.choose({ length })}
          />
        </>
      )}
      {from !== null && (
        <>
          <label className="flex cursor-pointer items-center justify-between gap-4">
            <span>
              <span className="block font-semibold">Take control</span>
              <span className="block text-sm text-muted-foreground">
                Mix by hand with a crossfader, tone controls and effects.
              </span>
            </span>
            <Switch data-testid="dj-manual" checked={manual || held} disabled={held} onCheckedChange={setManual} />
          </label>
          {(manual || held) && <DjDesk from={from} to={to} />}
        </>
      )}
    </>
  );
}

function Remote({ name }: { name: string }) {
  return (
    <div className="flex flex-col items-start gap-3">
      <p className="text-muted-foreground">{name} is playing. Open this page there to see and shape the mix.</p>
      <Button variant="secondary" onClick={() => player.dj.mixNow()}>
        <Zap />
        Mix now
      </Button>
    </div>
  );
}

export default function DjPanel() {
  const dj = usePlayerSelector((state) => state.dj);
  const device = useDjDevice();
  const available = useDjAvailable();
  let content: ReactNode = <Mix dj={dj} />;
  if (!available) {
    content = (
      <EmptyState
        icon={<Disc3 />}
        title="Not on this device yet"
        description={`${device?.name ?? "The playing device"} can't mix. Play in a browser to use the auto DJ.`}
      />
    );
  } else if (!dj.enabled) {
    content = (
      <EmptyState
        icon={<Disc3 />}
        title="Every song flows into the next"
        description="The auto DJ listens ahead, picks the right moment and mixes with real DJ effects. Your queue keeps its order. You can step in at any time."
        action={<Button onClick={() => player.dj.setEnabled(true)}>Start the auto DJ</Button>}
      />
    );
  } else if (device !== undefined) {
    content = <Remote name={device.name} />;
  }
  return (
    <div data-testid="dj-panel" className="@container flex h-full flex-col gap-5 overflow-auto overscroll-contain px-4 pb-4 [&>*]:shrink-0">
      <div className="flex items-center justify-between gap-4">
        <p className="poster pt-1 text-3xl">Auto DJ</p>
        {available && (
          <Switch
            aria-label="Auto DJ"
            data-testid="dj-switch"
            checked={dj.enabled}
            onCheckedChange={(on) => player.dj.setEnabled(on)}
          />
        )}
      </div>
      {content}
    </div>
  );
}
