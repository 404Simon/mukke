import { KeyRound, Plus, RefreshCw, Trash2, Users } from "lucide-react";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { api, unwrap } from "../../api/client";
import { useSession } from "../../data/session";
import { useMediaQuery, useRowHeight } from "../../shell/media";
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
import { formatBytes } from "../ingest/helpers";
import { ActivityTable } from "../playlists/ActivityTable";
import { formatCount } from "../playlists/format";
import { ConfirmDialog } from "./AdminUi";
import { isLastAdmin, sortUsers, storageOf } from "./admin-utils";
import type { StorageUsage, User, UserRole } from "./admin-types";
import { PasswordInput } from "../settings/PasswordInput";
import { VirtualList } from "../../ui/virtual-list";

const USER_GAP = 32;

function errorMessage(cause: unknown): string {
  return cause instanceof Error ? cause.message : "Please try again.";
}

function CreateUserDialog({
  onClose,
  onCreated,
}: {
  onClose: () => void;
  onCreated: () => void;
}) {
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [role, setRole] = useState<UserRole>("user");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (busy || username.trim().length === 0 || password.length === 0) return;
    setBusy(true);
    setError(null);
    try {
      const user = await unwrap(
        api.POST("/api/v1/admin/users", {
          body: { username: username.trim(), password, role },
        }),
      );
      toast({ title: "User created", description: user.username });
      onCreated();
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
        <DialogTitle>New user</DialogTitle>
        <DialogDescription>Create an account that can sign in to mukke.</DialogDescription>
        <form className="mt-4 flex flex-col gap-3" onSubmit={(event) => void submit(event)}>
          <div className="flex flex-col gap-1.5">
            <label htmlFor="new-user-username" className="text-sm font-medium">
              Username
            </label>
            <Input
              id="new-user-username"
              required
              autoComplete="off"
              autoCapitalize="none"
              enterKeyHint="done"
              value={username}
              onChange={(event) => setUsername(event.target.value)}
            />
          </div>
          <div className="flex flex-col gap-1.5">
            <label htmlFor="new-user-password" className="text-sm font-medium">
              Password
            </label>
            <Input
              id="new-user-password"
              type="password"
              required
              autoComplete="new-password"
              value={password}
              onChange={(event) => setPassword(event.target.value)}
            />
            <p className="text-sm text-muted-foreground">At least 10 characters.</p>
          </div>
          <div className="flex flex-col gap-1.5">
            <label htmlFor="new-user-role" className="text-sm font-medium">
              Role
            </label>
            <Select
              items={{ user: "User", admin: "Admin" }}
              value={role}
              onValueChange={(value) => {
                if (value === "admin" || value === "user") setRole(value);
              }}
            >
              <SelectTrigger id="new-user-role" aria-label="Role" className="w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="user">User</SelectItem>
                <SelectItem value="admin">Admin</SelectItem>
              </SelectContent>
            </Select>
          </div>
          {error !== null && (
            <p
              role="alert"
              className="rounded-md bg-danger/15 px-3 py-2 text-sm text-danger"
            >
              {error}
            </p>
          )}
          <div className="mt-2 flex justify-end gap-2">
            <Button variant="outline" disabled={busy} onClick={onClose}>
              Cancel
            </Button>
            <Button
              type="submit"
              disabled={busy || username.trim().length === 0 || password.length === 0}
            >
              {busy && <Spinner />}
              Create user
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function ResetPasswordDialog({
  user,
  onClose,
  onSaved,
}: {
  user: User;
  onClose: () => void;
  onSaved: (user: User) => void;
}) {
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (busy || password.length === 0) return;
    setBusy(true);
    setError(null);
    try {
      const saved = await unwrap(
        api.PATCH("/api/v1/admin/users/{id}", {
          params: { path: { id: user.id } },
          body: { password },
        }),
      );
      toast({ title: "Password reset", description: saved.username });
      onSaved(saved);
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
        <DialogTitle>Reset password</DialogTitle>
        <DialogDescription>Set a new password for {user.username}.</DialogDescription>
        <form className="mt-4 flex flex-col gap-3" onSubmit={(event) => void submit(event)}>
          <input type="text" autoComplete="username" value={user.username} readOnly hidden />
          <div className="flex flex-col gap-1.5">
            <label htmlFor="reset-user-password" className="text-sm font-medium">
              New password
            </label>
            <PasswordInput
              id="reset-user-password"
              required
              autoComplete="new-password"
              value={password}
              onChange={(event) => setPassword(event.target.value)}
            />
            <p className="text-sm text-muted-foreground">At least 10 characters.</p>
          </div>
          {error !== null && (
            <p
              role="alert"
              className="rounded-md bg-danger/15 px-3 py-2 text-sm text-danger"
            >
              {error}
            </p>
          )}
          <div className="mt-2 flex justify-end gap-2">
            <Button variant="outline" disabled={busy} onClick={onClose}>
              Cancel
            </Button>
            <Button type="submit" disabled={busy || password.length === 0}>
              {busy && <Spinner />}
              Reset password
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}

export function UsersPage() {
  const belowSm = useMediaQuery("(width < 40rem)");
  const headHeight = useRowHeight() + (belowSm ? 60 : 16);
  const tableHeight = belowSm ? 292 : 212;
  const currentUser = useSession((state) => state.user);
  const [users, setUsers] = useState<User[] | null>(null);
  const [storage, setStorage] = useState<StorageUsage | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [createOpen, setCreateOpen] = useState(false);
  const [resetTarget, setResetTarget] = useState<User | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<User | null>(null);
  const [pendingId, setPendingId] = useState<string | null>(null);
  const [deleting, setDeleting] = useState(false);

  const load = useCallback(async () => {
    try {
      const [list, usage] = await Promise.all([
        unwrap(api.GET("/api/v1/admin/users")),
        unwrap(api.GET("/api/v1/admin/storage")),
      ]);
      setUsers(sortUsers(list));
      setStorage(usage);
      setError(null);
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function changeRole(user: User, role: UserRole) {
    if (user.role === role) return;
    setPendingId(user.id);
    try {
      const saved = await unwrap(
        api.PATCH("/api/v1/admin/users/{id}", {
          params: { path: { id: user.id } },
          body: { role },
        }),
      );
      setUsers((previous) =>
        previous === null
          ? previous
          : sortUsers(previous.map((item) => (item.id === saved.id ? saved : item))),
      );
      toast({ title: "Role updated", description: `${saved.username} is now ${saved.role}` });
    } catch (cause) {
      toast({ title: "Couldn't change role", description: errorMessage(cause) });
    } finally {
      setPendingId(null);
    }
  }

  async function deleteUser(user: User) {
    setDeleting(true);
    try {
      await unwrap(
        api.DELETE("/api/v1/admin/users/{id}", {
          params: { path: { id: user.id } },
        }),
      );
      setUsers((previous) => previous?.filter((item) => item.id !== user.id) ?? previous);
      setDeleteTarget(null);
      toast({ title: "User deleted", description: user.username });
    } catch (cause) {
      toast({ title: "Couldn't delete user", description: errorMessage(cause) });
    } finally {
      setDeleting(false);
    }
  }

  return (
    <div className="flex flex-col gap-5 px-4 @2xl:px-7">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 className="poster pt-1 text-3xl">Users</h2>
          <p className="text-sm text-muted-foreground">
            {users === null || storage === null
              ? "Loading accounts"
              : `${formatCount(users.length, "account")} · ${formatBytes(storage.bytes)} in the library`}
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button variant="outline" size="icon" aria-label="Refresh users" title="Refresh" onClick={() => void load()}>
            <RefreshCw />
          </Button>
          <Button onClick={() => setCreateOpen(true)}>
            <Plus />
            New user
          </Button>
        </div>
      </div>

      {error !== null ? (
        <EmptyState
          icon={<Users />}
          title="Couldn't load users"
          description={error}
          action={
            <Button variant="outline" onClick={() => void load()}>
              Retry
            </Button>
          }
        />
      ) : users === null ? (
        <Spinner />
      ) : users.length === 0 ? (
        <EmptyState
          icon={<Users />}
          title="No users yet"
          description="Create the first account."
        />
      ) : (
        <div>
          <VirtualList
            items={users}
            rowHeight={headHeight + tableHeight + USER_GAP}
            getKey={(user) => user.id}
            renderItem={(user) => {
              const lastAdmin = isLastAdmin(users, user);
              const busy = pendingId === user.id;
              const usage = storage === null ? undefined : storageOf(storage, user);
              return (
                <div data-testid="user-row" data-username={user.username}>
                  <div
                    className="flex flex-col justify-center gap-2 py-1 sm:flex-row sm:items-center sm:gap-3 sm:py-0"
                    style={{ height: headHeight }}
                  >
                    <div className="min-w-0 sm:flex-1">
                      <p className="flex items-center gap-2 truncate font-semibold">
                        {user.username}
                        {currentUser?.id === user.id && (
                          <span className="rounded-full bg-foreground/12 px-2 py-0.5 text-xs font-semibold text-foreground">
                            You
                          </span>
                        )}
                      </p>
                      <p className="text-sm text-muted-foreground tabular">
                        {user.role}
                        {usage !== undefined && ` · ${formatBytes(usage.bytes)} used`}
                      </p>
                      {lastAdmin && (
                        <p className="text-sm text-muted-foreground">
                          Last admin. Promote another admin first.
                        </p>
                      )}
                    </div>
                    <div className="flex items-center gap-2 sm:contents">
                      <div className="w-full sm:w-32">
                        <Select
                          items={{ user: "User", admin: "Admin" }}
                          value={user.role}
                          disabled={lastAdmin || busy}
                          onValueChange={(value) => {
                            if (value === "admin" || value === "user") void changeRole(user, value);
                          }}
                        >
                          <SelectTrigger
                            aria-label={`Role for ${user.username}`}
                            className="w-full"
                          >
                            <SelectValue />
                          </SelectTrigger>
                          <SelectContent>
                            <SelectItem value="user">User</SelectItem>
                            <SelectItem value="admin">Admin</SelectItem>
                          </SelectContent>
                        </Select>
                      </div>
                      <div className="flex shrink-0 items-center justify-end gap-2">
                        <Button
                          variant="outline"
                          size="sm"
                          disabled={busy}
                          aria-label={`Reset password for ${user.username}`}
                          onClick={() => setResetTarget(user)}
                        >
                          <KeyRound />
                          <span className="hidden sm:inline">Reset password</span>
                        </Button>
                        <Button
                          variant="ghost"
                          size="icon"
                          disabled={lastAdmin || busy}
                          aria-label={`Delete ${user.username}`}
                          onClick={() => setDeleteTarget(user)}
                        >
                          <Trash2 />
                        </Button>
                      </div>
                    </div>
                  </div>
                  {usage !== undefined && (
                    <ActivityTable label={`Songs of ${user.username}`} activity={usage.activity} />
                  )}
                </div>
              );
            }}
          />
        </div>
      )}

      {createOpen && (
        <CreateUserDialog
          onClose={() => setCreateOpen(false)}
          onCreated={() => {
            setCreateOpen(false);
            void load();
          }}
        />
      )}
      {resetTarget !== null && (
        <ResetPasswordDialog
          user={resetTarget}
          onClose={() => setResetTarget(null)}
          onSaved={(saved) => {
            setUsers((previous) =>
              previous === null
                ? previous
                : sortUsers(previous.map((item) => (item.id === saved.id ? saved : item))),
            );
            setResetTarget(null);
          }}
        />
      )}
      <ConfirmDialog
        open={deleteTarget !== null}
        onOpenChange={(next) => {
          if (!next) setDeleteTarget(null);
        }}
        title="Delete user"
        description={
          deleteTarget === null
            ? ""
            : `Delete ${deleteTarget.username}? Their playlists, likes and history will be removed.`
        }
        confirmLabel="Delete"
        busy={deleting}
        onConfirm={() => {
          if (deleteTarget !== null) void deleteUser(deleteTarget);
        }}
      />
    </div>
  );
}
