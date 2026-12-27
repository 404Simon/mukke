import type { GuestPin, StorageUsage, User, UserStorage } from "./admin-types";

export type PinStatus = "active" | "expired" | "revoked";

export function pinStatus(pin: GuestPin, now: number): PinStatus {
  if (pin.revokedAt !== undefined && pin.revokedAt !== null) return "revoked";
  if (pin.expiresAt !== undefined && pin.expiresAt !== null && pin.expiresAt <= now) {
    return "expired";
  }
  return "active";
}

export function isLastAdmin(users: readonly User[], user: User): boolean {
  if (user.role !== "admin") return false;
  return users.filter((candidate) => candidate.role === "admin").length <= 1;
}

export function storageOf(usage: StorageUsage, user: User): UserStorage | undefined {
  return usage.users.find(({ userId }) => userId === user.id);
}

export const EXPIRY_OPTIONS = [
  { value: "1d", label: "1 day", ms: 24 * 60 * 60 * 1000 },
  { value: "7d", label: "7 days", ms: 7 * 24 * 60 * 60 * 1000 },
  { value: "30d", label: "30 days", ms: 30 * 24 * 60 * 60 * 1000 },
  { value: "never", label: "Never", ms: null },
] as const;

export type ExpiryValue = (typeof EXPIRY_OPTIONS)[number]["value"];

export function expiryTimestamp(value: ExpiryValue, now: number): number | null {
  const option = EXPIRY_OPTIONS.find((candidate) => candidate.value === value);
  if (option === undefined || option.ms === null) return null;
  return now + option.ms;
}

export function guestLoginUrl(origin: string, pin: string): string {
  return `${origin}/guest?pin=${encodeURIComponent(pin)}`;
}

export function formatDateTime(value: number | null | undefined): string {
  if (value === undefined || value === null) return "—";
  return new Date(value).toLocaleString([], { dateStyle: "medium", timeStyle: "short" });
}

export function sortUsers(users: readonly User[]): User[] {
  return [...users].sort((a, b) => a.username.localeCompare(b.username, undefined, { sensitivity: "base" }));
}
