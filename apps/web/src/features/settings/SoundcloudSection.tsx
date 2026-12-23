import { ExternalLink, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { api, unwrap } from "../../api/client";
import type { components } from "../../api/schema";
import { Button } from "../../ui/button";
import { Input } from "../../ui/input";
import { Spinner } from "../../ui/spinner";
import { toast } from "../../ui/toast";
import { Section } from "./Section";

type SoundcloudSync = components["schemas"]["SoundcloudSync"];

const POLL_MS = 5000;

function plural(count: number, noun: string): string {
  return `${count} ${noun}${count === 1 ? "" : "s"}`;
}

function summary({ imported, waiting }: SoundcloudSync): string {
  const done = `${plural(imported, "liked song")} imported`;
  return waiting > 0 ? `${done}, ${waiting} to go` : `${done}. New likes arrive within the hour.`;
}

function Connect({ onConnect }: { onConnect: (profile: string) => Promise<void> }) {
  const [profile, setProfile] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (busy || profile.trim().length === 0) return;
    setBusy(true);
    setError(null);
    try {
      await onConnect(profile);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Couldn't connect SoundCloud");
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="flex max-w-md flex-col gap-3" onSubmit={(event) => void submit(event)}>
      <label htmlFor="settings-soundcloud" className="font-medium">
        Your profile link
      </label>
      <Input
        id="settings-soundcloud"
        value={profile}
        autoCapitalize="none"
        autoComplete="off"
        spellCheck={false}
        placeholder="soundcloud.com/your-name"
        onChange={(event) => setProfile(event.target.value)}
      />
      {error !== null && (
        <p role="alert" className="rounded-md bg-danger/15 px-3 py-2 text-sm text-danger">
          {error}
        </p>
      )}
      <div>
        <Button type="submit" disabled={busy || profile.trim().length === 0}>
          {busy && <Spinner />}
          Import likes
        </Button>
      </div>
    </form>
  );
}

export function SoundcloudSection() {
  const [sync, setSync] = useState<SoundcloudSync | null>(null);
  const busy = sync !== null && sync.waiting > 0;

  const load = useCallback(async () => {
    setSync(await unwrap(api.GET("/api/v1/soundcloud")));
  }, []);

  useEffect(() => {
    void load().catch(() => undefined);
    if (!busy) return;
    const timer = window.setInterval(() => void load().catch(() => undefined), POLL_MS);
    return () => window.clearInterval(timer);
  }, [busy, load]);

  async function run(action: () => Promise<unknown>) {
    try {
      await action();
      await load();
    } catch (cause) {
      toast({ title: cause instanceof Error ? cause.message : "Please try again" });
    }
  }

  return (
    <Section title="SoundCloud" description="Copies the songs you like on SoundCloud to your library and keeps them in sync.">
      {sync === null ? (
        <Spinner />
      ) : sync.profile === null || sync.profile === undefined ? (
        <Connect
          onConnect={async (profile) => {
            setSync(await unwrap(api.PUT("/api/v1/soundcloud", { body: { profile } })));
          }}
        />
      ) : (
        <div className="flex flex-col gap-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="min-w-0">
              <p className="truncate font-medium">{sync.profile}</p>
              <p className="text-sm text-muted-foreground tabular">{sync.error ?? summary(sync)}</p>
            </div>
            <div className="flex gap-2">
              <Button
                variant="outline"
                size="sm"
                onClick={() => void run(() => unwrap(api.POST("/api/v1/soundcloud/sync")))}
              >
                <RefreshCw />
                Sync now
              </Button>
              <Button
                variant="ghost"
                size="sm"
                onClick={() => void run(() => unwrap(api.DELETE("/api/v1/soundcloud")))}
              >
                Disconnect
              </Button>
            </div>
          </div>
          {sync.failed.length > 0 && (
            <details className="text-sm">
              <summary className="cursor-pointer font-medium">
                {plural(sync.failed.length, "song")} couldn't be imported
              </summary>
              <ul className="mt-2 flex flex-col gap-2">
                {sync.failed.map((song) => (
                  <li key={song.url}>
                    <a
                      href={song.url}
                      target="_blank"
                      rel="noreferrer"
                      className="inline-flex max-w-full items-center gap-1.5 hover:underline"
                    >
                      <span className="truncate">{song.title}</span>
                      <ExternalLink className="size-3.5 shrink-0" />
                    </a>
                    <p className="line-clamp-2 text-muted-foreground">{song.error}</p>
                  </li>
                ))}
              </ul>
            </details>
          )}
        </div>
      )}
    </Section>
  );
}
