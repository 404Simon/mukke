import { Laptop, LogOut, Moon, Monitor, Smartphone, Sun } from "lucide-react";
import { useCallback, useEffect, useState, type FormEvent, type ReactNode } from "react";
import { api, unwrap } from "../../api/client";
import type { Device } from "../../api/types";
import {
  applyAudioPreferences,
  MAX_CROSSFADE_SECONDS,
  player,
  readAudioPreferences,
  updateAudioPreferences,
  type AudioPreferences,
  type ReplayGainMode,
} from "../../audio";
import { logout, useSession } from "../../data/session";
import { getDeviceName, setDeviceName } from "../../data/ws";
import { useTheme, type ThemeMode } from "../../shell/theme";
import { Button } from "../../ui/button";
import { EmptyState } from "../../ui/empty-state";
import { Input } from "../../ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "../../ui/select";
import { Slider } from "../../ui/slider";
import { Spinner } from "../../ui/spinner";
import { toast } from "../../ui/toast";
import { PasswordInput } from "./PasswordInput";
import { VirtualList } from "../../ui/virtual-list";

function formatTimestamp(value: number | null | undefined): string {
  if (value === undefined || value === null) return "Never";
  return new Date(value).toLocaleString([], { dateStyle: "medium", timeStyle: "short" });
}

function Section({
  title,
  description,
  children,
}: {
  title: string;
  description?: string;
  children: ReactNode;
}) {
  return (
    <section className="rounded-[var(--radius-lg)] border border-border bg-card p-4 text-card-foreground shadow-xs sm:p-5">
      <div className="mb-4">
        <h2 className="text-sm font-semibold">{title}</h2>
        {description !== undefined && (
          <p className="mt-0.5 text-sm text-muted-foreground">{description}</p>
        )}
      </div>
      {children}
    </section>
  );
}

function SettingRow({
  label,
  htmlFor,
  description,
  children,
}: {
  label: string;
  htmlFor?: string;
  description?: string;
  children: ReactNode;
}) {
  return (
    <div className="flex flex-col gap-2 border-b border-border/60 py-3 first:pt-0 last:border-b-0 last:pb-0 sm:flex-row sm:items-center sm:justify-between sm:gap-6">
      <div className="min-w-0">
        {htmlFor !== undefined ? (
          <label htmlFor={htmlFor} className="text-sm font-medium">
            {label}
          </label>
        ) : (
          <p className="text-sm font-medium">{label}</p>
        )}
        {description !== undefined && (
          <p className="mt-0.5 text-xs text-muted-foreground">{description}</p>
        )}
      </div>
      <div className="shrink-0 sm:min-w-48">{children}</div>
    </div>
  );
}

const THEME_OPTIONS: { mode: ThemeMode; label: string; icon: typeof Sun }[] = [
  { mode: "system", label: "System", icon: Monitor },
  { mode: "light", label: "Light", icon: Sun },
  { mode: "dark", label: "Dark", icon: Moon },
];

const REPLAY_GAIN_OPTIONS: { value: ReplayGainMode; label: string }[] = [
  { value: "auto", label: "Auto" },
  { value: "track", label: "Track" },
  { value: "album", label: "Album" },
  { value: "off", label: "Off" },
];

function clientIcon(client: Device["client"]) {
  if (client === "android") return Smartphone;
  if (client === "desktop") return Laptop;
  return Monitor;
}

function AccountSection() {
  const name = useSession((state) => state.user?.username ?? "");
  const [currentPassword, setCurrentPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (busy || currentPassword.length === 0 || newPassword.length === 0) return;
    setBusy(true);
    setError(null);
    try {
      await unwrap(
        api.POST("/api/v1/auth/password", {
          body: { currentPassword, newPassword },
        }),
      );
      setCurrentPassword("");
      setNewPassword("");
      toast({ title: "Password changed" });
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Couldn't change password");
    } finally {
      setBusy(false);
    }
  }

  return (
    <Section title="Account" description="Change the password for your account.">
      <form className="flex max-w-md flex-col gap-3" onSubmit={(event) => void submit(event)}>
        <input type="text" autoComplete="username" value={name} readOnly hidden />
        <div className="flex flex-col gap-1.5">
          <label htmlFor="settings-current-password" className="text-sm font-medium">
            Current password
          </label>
          <PasswordInput
            id="settings-current-password"
            autoComplete="current-password"
            value={currentPassword}
            onChange={(event) => setCurrentPassword(event.target.value)}
          />
        </div>
        <div className="flex flex-col gap-1.5">
          <label htmlFor="settings-new-password" className="text-sm font-medium">
            New password
          </label>
          <PasswordInput
            id="settings-new-password"
            autoComplete="new-password"
            value={newPassword}
            onChange={(event) => setNewPassword(event.target.value)}
          />
          <p className="text-xs text-muted-foreground">At least 10 characters.</p>
        </div>
        {error !== null && (
          <p
            role="alert"
            className="rounded-[var(--control-radius)] bg-red-500/10 px-3 py-2 text-sm text-red-600 dark:text-red-400"
          >
            {error}
          </p>
        )}
        <div>
          <Button
            type="submit"
            disabled={busy || currentPassword.length === 0 || newPassword.length === 0}
          >
            {busy && <Spinner className="text-primary-foreground" />}
            Change password
          </Button>
        </div>
      </form>
    </Section>
  );
}

function DevicesSection() {
  const [devices, setDevices] = useState<Device[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      const list = await unwrap(api.GET("/api/v1/auth/devices"));
      setDevices(list);
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Couldn't load devices");
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function logOutDevice(device: Device) {
    setBusyId(device.id);
    try {
      await unwrap(
        api.DELETE("/api/v1/auth/devices/{id}", {
          params: { path: { id: device.id } },
        }),
      );
      if (device.current) {
        await logout();
        return;
      }
      toast({ title: "Device logged out", description: device.name });
      await load();
    } catch (cause) {
      toast({
        title: "Couldn't log out device",
        description: cause instanceof Error ? cause.message : "Please try again.",
      });
    } finally {
      setBusyId(null);
    }
  }

  if (error !== null) {
    return (
      <Section title="Devices">
        <EmptyState
          title="Couldn't load devices"
          description={error}
          action={
            <Button variant="outline" size="sm" onClick={() => void load()}>
              Retry
            </Button>
          }
        />
      </Section>
    );
  }

  if (devices === null) {
    return (
      <Section title="Devices">
        <Spinner />
      </Section>
    );
  }

  return (
    <Section title="Devices" description="Every device signed in to your account.">
      <VirtualList
        className="max-h-[70dvh]"
        items={devices}
        rowHeight={56}
        getKey={(device) => device.id}
        renderItem={(device) => {
          const Icon = clientIcon(device.client);
          return (
            <div
              data-testid="device-row"
              className="flex h-14 items-center gap-3 border-b border-border/60 pr-1"
            >
              <span className="grid size-8 shrink-0 place-items-center rounded-[var(--control-radius)] bg-muted text-muted-foreground">
                <Icon className="size-4" />
              </span>
              <div className="min-w-0 flex-1">
                <p className="flex items-center gap-2 truncate text-sm font-medium">
                  {device.name}
                  {device.current && (
                    <span className="rounded-full bg-primary/10 px-2 py-0.5 text-[11px] font-medium text-primary">
                      This device
                    </span>
                  )}
                </p>
                <p className="truncate text-xs text-muted-foreground">
                  {device.client} · Last seen {formatTimestamp(device.lastSeenAt)}
                </p>
              </div>
              <Button
                variant="outline"
                size="sm"
                disabled={busyId === device.id}
                aria-label={`Log out ${device.name}`}
                onClick={() => void logOutDevice(device)}
              >
                {busyId === device.id ? <Spinner /> : <LogOut className="size-4" />}
                Log out
              </Button>
            </div>
          );
        }}
      />
    </Section>
  );
}

function PlaybackSection() {
  const [preferences, setPreferences] = useState<AudioPreferences>(() => readAudioPreferences());
  const [thresholdText, setThresholdText] = useState(() => {
    const value = preferences.eternalThreshold;
    return value === null ? "" : String(value);
  });

  function save(patch: Partial<AudioPreferences>) {
    const next = updateAudioPreferences(patch);
    setPreferences(next);
    applyAudioPreferences(player);
  }

  function changeThreshold(raw: string) {
    setThresholdText(raw);
    const trimmed = raw.trim();
    if (trimmed === "") {
      save({ eternalThreshold: null });
      return;
    }
    const parsed = Number(trimmed);
    if (Number.isFinite(parsed) && parsed >= 0 && parsed <= 1) {
      save({ eternalThreshold: parsed });
    }
  }

  function resetThresholdText() {
    const stored = readAudioPreferences().eternalThreshold;
    setThresholdText(stored === null ? "" : String(stored));
  }

  return (
    <Section title="Playback" description="Audio settings are stored in this browser.">
      <SettingRow
        label="ReplayGain"
        description="Track or album gain. Auto uses album gain for album queues."
      >
        <Select
          items={{ auto: "Auto", track: "Track", album: "Album", off: "Off" }}
          value={preferences.replayGain}
          onValueChange={(value) => {
            if (typeof value === "string") save({ replayGain: value as ReplayGainMode });
          }}
        >
          <SelectTrigger aria-label="ReplayGain mode" className="w-full">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {REPLAY_GAIN_OPTIONS.map((option) => (
              <SelectItem key={option.value} value={option.value}>
                {option.label}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </SettingRow>
      <SettingRow
        label="Crossfade"
        description="Overlap between tracks. Off plays gaplessly."
      >
        <div className="flex items-center gap-3">
          <Slider
            aria-label="Crossfade length"
            min={0}
            max={MAX_CROSSFADE_SECONDS}
            step={0.5}
            value={preferences.crossfadeSeconds}
            onValueChange={(value) => save({ crossfadeSeconds: value })}
          />
          <span className="w-12 shrink-0 text-right text-sm text-muted-foreground tabular">
            {preferences.crossfadeSeconds === 0
              ? "Off"
              : `${preferences.crossfadeSeconds.toFixed(1)} s`}
          </span>
        </div>
      </SettingRow>
      <SettingRow
        label="Eternal threshold"
        htmlFor="settings-eternal-threshold"
        description="Branch distance threshold between 0 and 1. Leave empty for auto."
      >
        <Input
          id="settings-eternal-threshold"
          type="text"
          inputMode="decimal"
          min={0}
          max={1}
          step={0.05}
          placeholder="Auto"
          value={thresholdText}
          onChange={(event) => changeThreshold(event.target.value)}
          onBlur={resetThresholdText}
        />
      </SettingRow>
    </Section>
  );
}

export function SettingsPage() {
  const role = useSession((state) => state.user?.role);
  const theme = useTheme((state) => state.mode);
  const setTheme = useTheme((state) => state.setMode);
  const [deviceName, setDeviceNameState] = useState(() => getDeviceName());
  const account = role === "user" || role === "admin";

  function changeDeviceName(value: string) {
    setDeviceNameState(value);
    setDeviceName(value);
  }

  return (
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-4 p-4 sm:p-6">
      <header>
        <h1 className="text-xl font-semibold tracking-tight">Settings</h1>
        <p className="mt-0.5 text-sm text-muted-foreground">
          Personalize mukke on this browser and manage your account.
        </p>
      </header>

      <Section title="Appearance" description="Choose how mukke looks on this browser.">
        <SettingRow label="Theme" description="Follow the system or pick a fixed mode.">
          <Select
            value={theme}
            onValueChange={(value) => {
              if (value === "system" || value === "light" || value === "dark") setTheme(value);
            }}
          >
            <SelectTrigger aria-label="Theme" className="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {THEME_OPTIONS.map((option) => {
                const Icon = option.icon;
                return (
                  <SelectItem key={option.mode} value={option.mode}>
                    <span className="flex items-center gap-2">
                      <Icon className="size-4" />
                      {option.label}
                    </span>
                  </SelectItem>
                );
              })}
            </SelectContent>
          </Select>
        </SettingRow>
      </Section>

      {account && <PlaybackSection />}

      <Section title="This browser" description="Used when this browser logs in to a server.">
        <SettingRow
          label="Device name"
          htmlFor="settings-device-name"
          description="Shown in the device list and the Connect picker."
        >
          <Input
            id="settings-device-name"
            autoCapitalize="none"
            enterKeyHint="done"
            value={deviceName}
            onChange={(event) => changeDeviceName(event.target.value)}
            onBlur={() => {
              setDeviceName(deviceName);
              setDeviceNameState(getDeviceName());
            }}
          />
        </SettingRow>
      </Section>

      {account && (
        <>
          <AccountSection />
          <DevicesSection />
        </>
      )}
    </div>
  );
}
