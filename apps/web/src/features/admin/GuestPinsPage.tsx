import { Copy, KeyRound, Plus, RefreshCw, Smartphone } from "lucide-react";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { api, unwrap } from "../../api/client";
import { cssPx, useMediaQuery } from "../../shell/media";
import { Button } from "../../ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "../../ui/dialog";
import { EmptyState } from "../../ui/empty-state";
import { Input } from "../../ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "../../ui/select";
import { Spinner } from "../../ui/spinner";
import { toast } from "../../ui/toast";
import { cn } from "../../ui/utils";
import { ConfirmDialog } from "./AdminUi";
import { QrCode } from "./QrCode";
import {
  EXPIRY_OPTIONS,
  expiryTimestamp,
  formatDateTime,
  guestLoginUrl,
  pinStatus,
  type ExpiryValue,
} from "./admin-utils";
import type { CreatedGuestPin, GuestPin } from "./admin-types";
import { VirtualList } from "../../ui/virtual-list";

function errorMessage(cause: unknown): string {
  return cause instanceof Error ? cause.message : "Please try again.";
}

async function copyText(text: string): Promise<void> {
  if (typeof navigator !== "undefined" && navigator.clipboard !== undefined) {
    await navigator.clipboard.writeText(text);
    return;
  }
  const textarea = document.createElement("textarea");
  textarea.value = text;
  textarea.style.position = "fixed";
  textarea.style.opacity = "0";
  document.body.append(textarea);
  textarea.select();
  const ok = document.execCommand("copy");
  textarea.remove();
  if (!ok) throw new Error("Copy failed");
}

function CreatePinDialog({
  onClose,
  onCreated,
}: {
  onClose: () => void;
  onCreated: (created: CreatedGuestPin) => void;
}) {
  const [label, setLabel] = useState("");
  const [expiry, setExpiry] = useState<ExpiryValue>("7d");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (busy || label.trim().length === 0) return;
    setBusy(true);
    setError(null);
    try {
      const expiresAt = expiryTimestamp(expiry, Date.now());
      const created = await unwrap(
        api.POST("/api/v1/admin/guest-pins", {
          body: {
            label: label.trim(),
            ...(expiresAt === null ? {} : { expiresAt }),
          },
        }),
      );
      onCreated(created);
    } catch (cause) {
      setError(errorMessage(cause));
      setBusy(false);
    }
  }

  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next && !busy) onClose();
      }}
    >
      <DialogContent>
        <DialogTitle>New guest PIN</DialogTitle>
        <DialogDescription>Guests can browse and play without changing anything.</DialogDescription>
        <form className="mt-4 flex flex-col gap-3" onSubmit={(event) => void submit(event)}>
          <div className="flex flex-col gap-1.5">
            <label htmlFor="new-pin-label" className="text-sm font-medium">
              Label
            </label>
            <Input
              id="new-pin-label"
              autoCapitalize="none"
              enterKeyHint="done"
              required
              value={label}
              onChange={(event) => setLabel(event.target.value)}
              placeholder="Kitchen tablet"
            />
          </div>
          <div className="flex flex-col gap-1.5">
            <label htmlFor="new-pin-expiry" className="text-sm font-medium">
              Expiry
            </label>
            <Select
              items={{ "1d": "1 day", "7d": "7 days", "30d": "30 days", never: "Never" }}
              value={expiry}
              onValueChange={(value) => {
                if (EXPIRY_OPTIONS.some((option) => option.value === value)) {
                  setExpiry(value as ExpiryValue);
                }
              }}
            >
              <SelectTrigger id="new-pin-expiry" aria-label="Expiry" className="w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {EXPIRY_OPTIONS.map((option) => (
                  <SelectItem key={option.value} value={option.value}>
                    {option.label}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          {error !== null && (
            <p
              role="alert"
              className="rounded-[var(--control-radius)] bg-red-500/10 px-3 py-2 text-sm text-red-600 dark:text-red-400"
            >
              {error}
            </p>
          )}
          <div className="mt-2 flex justify-end gap-2">
            <Button variant="outline" disabled={busy} onClick={onClose}>
              Cancel
            </Button>
            <Button type="submit" disabled={busy || label.trim().length === 0}>
              {busy && <Spinner className="text-primary-foreground" />}
              Create PIN
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function CreatedPinDialog({
  created,
  onClose,
}: {
  created: CreatedGuestPin;
  onClose: () => void;
}) {
  const url = guestLoginUrl(
    typeof window === "undefined" ? "" : window.location.origin,
    created.pin,
  );

  async function copy() {
    try {
      await copyText(created.pin);
      toast({ title: "PIN copied" });
    } catch {
      toast({ title: "Couldn't copy PIN", description: created.pin });
    }
  }

  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
    >
      <DialogContent data-testid="created-pin-dialog">
        <DialogTitle>Guest PIN created</DialogTitle>
        <DialogDescription>
          Copy the PIN or share the QR code now. It will not be shown again.
        </DialogDescription>
        <div className="mt-4 flex flex-col items-center gap-3">
          <p className="text-sm font-medium text-muted-foreground">{created.label}</p>
          <p
            data-testid="new-pin-value"
            className="font-mono text-3xl font-semibold tracking-[0.25em] tabular sm:text-4xl"
          >
            {created.pin}
          </p>
          <Button variant="outline" onClick={() => void copy()}>
            <Copy className="size-4" />
            Copy PIN
          </Button>
          <QrCode
            value={url}
            className="size-44 p-1"
            label={`Guest login QR code for ${created.label}`}
          />
          <p className="max-w-full break-all text-center text-xs text-muted-foreground">{url}</p>
          <Button className="w-full sm:w-auto" onClick={onClose}>
            Done
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}

const STATUS_STYLES: Record<string, string> = {
  active: "bg-emerald-500/10 text-emerald-700 dark:text-emerald-400",
  expired: "bg-amber-500/10 text-amber-700 dark:text-amber-400",
  revoked: "bg-muted text-muted-foreground",
};

export function GuestPinsPage() {
  const belowSm = useMediaQuery("(width < 40rem)");
  const rowHeight = belowSm ? cssPx("--row-h", 48) + 48 : 80;
  const [pins, setPins] = useState<GuestPin[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [createOpen, setCreateOpen] = useState(false);
  const [created, setCreated] = useState<CreatedGuestPin | null>(null);
  const [revokeTarget, setRevokeTarget] = useState<GuestPin | null>(null);
  const [revoking, setRevoking] = useState(false);

  const load = useCallback(async () => {
    try {
      const list = await unwrap(api.GET("/api/v1/admin/guest-pins"));
      setPins(list);
      setError(null);
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function revoke(pin: GuestPin) {
    setRevoking(true);
    try {
      await unwrap(
        api.DELETE("/api/v1/admin/guest-pins/{id}", {
          params: { path: { id: pin.id } },
        }),
      );
      setRevokeTarget(null);
      toast({ title: "Guest PIN revoked", description: pin.label });
      await load();
    } catch (cause) {
      toast({ title: "Couldn't revoke PIN", description: errorMessage(cause) });
    } finally {
      setRevoking(false);
    }
  }

  const now = Date.now();

  return (
    <div className="flex flex-col gap-4 p-4 sm:p-6">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 className="text-base font-semibold">Guest PINs</h2>
          <p className="text-sm text-muted-foreground">
            Temporary access for guests. Revoking a PIN logs out all of its devices.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button variant="outline" size="icon" aria-label="Refresh guest PINs" title="Refresh" onClick={() => void load()}>
            <RefreshCw className="size-4" />
          </Button>
          <Button onClick={() => setCreateOpen(true)}>
            <Plus className="size-4" />
            New PIN
          </Button>
        </div>
      </div>

      {error !== null ? (
        <EmptyState
          icon={<KeyRound className="size-5" />}
          title="Couldn't load guest PINs"
          description={error}
          action={
            <Button variant="outline" onClick={() => void load()}>
              Retry
            </Button>
          }
        />
      ) : pins === null ? (
        <Spinner />
      ) : pins.length === 0 ? (
        <EmptyState
          icon={<KeyRound className="size-5" />}
          title="No guest PINs yet"
          description="Create a PIN to let a guest listen without an account."
          action={
            <Button onClick={() => setCreateOpen(true)}>
              <Plus className="size-4" />
              New PIN
            </Button>
          }
        />
      ) : (
        <div className="rounded-[var(--radius-lg)] border border-border bg-card px-4">
          <VirtualList
            className="max-h-[70dvh]"
            items={pins}
            rowHeight={rowHeight}
            getKey={(pin) => pin.id}
            renderItem={(pin) => {
              const status = pinStatus(pin, now);
              const activeDevices = pin.activeDevices;
              return (
                <div
                  data-testid="guest-pin-row"
                  data-pin-id={pin.id}
                  data-pin-label={pin.label}
                  className="flex h-full flex-col justify-center gap-1 border-b border-border/60 py-1 last:border-b-0 sm:h-20 sm:flex-row sm:items-center sm:gap-3 sm:py-0"
                >
                  <div className="min-w-0 sm:flex-1">
                    <p className="flex items-center gap-2 truncate text-sm font-medium">
                      {pin.label}
                      <span
                        className={cn(
                          "rounded-full px-2 py-0.5 text-[11px] font-medium capitalize",
                          STATUS_STYLES[status],
                        )}
                      >
                        {status}
                      </span>
                    </p>
                    <p className="mt-0.5 whitespace-normal text-xs text-muted-foreground">
                      Created {formatDateTime(pin.createdAt)} ·{" "}
                      {pin.expiresAt === undefined || pin.expiresAt === null
                        ? "Never expires"
                        : `Expires ${formatDateTime(pin.expiresAt)}`}
                    </p>
                  </div>
                  <div className="flex items-center gap-2 sm:contents">
                    <div
                      data-testid="pin-active-devices"
                      className="flex shrink-0 items-center gap-1.5 text-xs text-muted-foreground tabular"
                    >
                      <Smartphone className="size-4" />
                      {activeDevices === 1 ? "1 active device" : `${activeDevices} active devices`}
                    </div>
                    {status === "revoked" ? (
                      <span className="shrink-0 text-xs text-muted-foreground sm:w-20 sm:text-right">
                        Revoked
                      </span>
                    ) : (
                      <Button
                        variant="outline"
                        size="sm"
                        className="shrink-0"
                        aria-label={`Revoke ${pin.label}`}
                        onClick={() => setRevokeTarget(pin)}
                      >
                        Revoke
                      </Button>
                    )}
                  </div>
                </div>
              );
            }}
          />
        </div>
      )}

      {createOpen && (
        <CreatePinDialog
          onClose={() => setCreateOpen(false)}
          onCreated={(createdPin) => {
            setCreateOpen(false);
            setCreated(createdPin);
            const guestPin: GuestPin = {
              id: createdPin.id,
              label: createdPin.label,
              createdAt: createdPin.createdAt,
              expiresAt: createdPin.expiresAt,
              revokedAt: createdPin.revokedAt,
              activeDevices: createdPin.activeDevices,
            };
            setPins((previous) => (previous === null ? previous : [guestPin, ...previous]));
          }}
        />
      )}
      {created !== null && (
        <CreatedPinDialog created={created} onClose={() => setCreated(null)} />
      )}
      <ConfirmDialog
        open={revokeTarget !== null}
        onOpenChange={(next) => {
          if (!next) setRevokeTarget(null);
        }}
        title="Revoke guest PIN"
        description={
          revokeTarget === null
            ? ""
            : `Revoke the PIN for ${revokeTarget.label}? Every guest device using it is logged out.`
        }
        confirmLabel="Revoke PIN"
        busy={revoking}
        onConfirm={() => {
          if (revokeTarget !== null) void revoke(revokeTarget);
        }}
      />
    </div>
  );
}
