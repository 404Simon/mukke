import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, test } from "vitest";
import {
  expiryTimestamp,
  formatDateTime,
  guestLoginUrl,
  isLastAdmin,
  pinStatus,
  sortUsers,
  storageOf,
} from "./admin-utils";
import type { GuestPin, User } from "./admin-types";
import { QrCode } from "./QrCode";

const NOW = 1_700_000_000_000;

function pin(patch: Partial<GuestPin> = {}): GuestPin {
  return {
    id: "pin-1",
    label: "Kitchen",
    createdAt: NOW,
    expiresAt: null,
    revokedAt: null,
    activeDevices: 0,
    ...patch,
  };
}

function user(id: string, username: string, role: User["role"]): User {
  return { id, username, role };
}

describe("admin helpers", () => {
  test("classifies active, expired and revoked guard PINs", () => {
    expect(pinStatus(pin(), NOW)).toBe("active");
    expect(pinStatus(pin({ expiresAt: NOW + 1000 }), NOW)).toBe("active");
    expect(pinStatus(pin({ expiresAt: NOW - 1 }), NOW)).toBe("expired");
    expect(pinStatus(pin({ revokedAt: NOW - 1, expiresAt: null }), NOW)).toBe("revoked");
  });

  test("computes expiry timestamps for each expiry option", () => {
    expect(expiryTimestamp("1d", NOW)).toBe(NOW + 86_400_000);
    expect(expiryTimestamp("7d", NOW)).toBe(NOW + 7 * 86_400_000);
    expect(expiryTimestamp("30d", NOW)).toBe(NOW + 30 * 86_400_000);
    expect(expiryTimestamp("never", NOW)).toBeNull();
  });

  test("prevents deleting or demoting the last admin", () => {
    const root = user("1", "dev", "admin");
    const listener = user("2", "alice", "user");
    expect(isLastAdmin([root, listener], root)).toBe(true);
    expect(isLastAdmin([root, listener], listener)).toBe(false);
    const secondAdmin = user("3", "bob", "admin");
    expect(isLastAdmin([root, secondAdmin], root)).toBe(false);
  });

  test("finds the usage of a user", () => {
    const [root, listener] = [user("1", "dev", "admin"), user("2", "alice", "user")];
    const usage = { bytes: 900, users: [{ userId: "1", bytes: 700, activity: [] }] };
    expect(storageOf(usage, root)?.bytes).toBe(700);
    expect(storageOf(usage, listener)).toBeUndefined();
  });

  test("builds guest login URLs from the public origin and sorts users", () => {
    expect(guestLoginUrl("https://music.example.org", "012345678901")).toBe(
      "https://music.example.org/guest?pin=012345678901",
    );
    expect(
      sortUsers([user("1", "Zoe", "user"), user("2", "alice", "admin")]).map((item) => item.username),
    ).toEqual(["alice", "Zoe"]);
    expect(formatDateTime(null)).toBe("—");
  });
});

describe("QrCode", () => {
  let container: HTMLDivElement | null = null;
  let root: Root | null = null;

  afterEach(() => {
    act(() => {
      root?.unmount();
    });
    container?.remove();
    root = null;
    container = null;
  });

  test("renders an SVG QR code for the guest URL", () => {
    container = document.createElement("div");
    document.body.append(container);
    root = createRoot(container);
    act(() => {
      root?.render(
        createElement(QrCode, {
          value: "https://music.example.org/guest?pin=012345678901",
          label: "Guest QR",
        }),
      );
    });
    const svg = container.querySelector('[data-testid="pin-qr"]');
    expect(svg).not.toBeNull();
    expect(svg?.getAttribute("aria-label")).toBe("Guest QR");
    expect(svg?.getAttribute("viewBox")).toMatch(/^0 0 \d+ \d+$/);
    expect(container.querySelector("path")?.getAttribute("d")?.length).toBeGreaterThan(100);
  });
});
