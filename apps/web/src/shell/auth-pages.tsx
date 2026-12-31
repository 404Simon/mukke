import { Delete, X } from "lucide-react";
import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import { useRouter, useRouterState } from "@tanstack/react-router";
import { guestLogin, login, useSession } from "../data/session";
import { PasswordInput } from "../features/settings/PasswordInput";
import { Button } from "../ui/button";
import { Input } from "../ui/input";
import { Spinner } from "../ui/spinner";

function nextPath(searchStr: string): string {
  const value = new URLSearchParams(searchStr).get("next");
  if (value === null || !value.startsWith("/") || value.startsWith("//")) return "/";
  return value;
}

function AuthLayout({
  title,
  subtitle,
  children,
}: {
  title: string;
  subtitle: string;
  children: ReactNode;
}) {
  return (
    <main className="h-dvh overflow-y-auto bg-background text-foreground">
      <div className="grid min-h-full lg:grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)]">
        <div className="flex flex-col justify-between bg-primary px-5 pt-6 pb-4 text-primary-foreground lg:p-10">
          <p className="poster text-[clamp(5rem,30vw,24rem)] leading-[0.75] lg:text-[clamp(12rem,24vw,34rem)]">
            mukke
          </p>
          <p className="poster hidden max-w-md text-5xl lg:block">Play your own records.</p>
        </div>
        <div className="grid place-items-center px-5 py-8">
          <div className="w-full max-w-sm">
            <h1 className="poster text-6xl">{title}</h1>
            <p className="mt-2 mb-6 text-muted-foreground">{subtitle}</p>
            {children}
          </div>
        </div>
      </div>
    </main>
  );
}

function FormError({ message }: { message: string | null }) {
  if (message === null) return null;
  return (
    <p role="alert" className="rounded-md bg-danger/15 px-3 py-2 text-sm text-danger">
      {message}
    </p>
  );
}

function useAuthenticatedRedirect() {
  const router = useRouter();
  const searchStr = useRouterState({ select: (state) => state.location.searchStr });
  const status = useSession((state) => state.status);
  const next = nextPath(searchStr);
  useEffect(() => {
    if (status === "authenticated") router.history.replace(next);
  }, [status, next, router]);
}

export function LoginPage() {
  const router = useRouter();
  useAuthenticatedRedirect();
  const status = useSession((state) => state.status);
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      await login(username.trim(), password);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Login failed");
      setBusy(false);
    }
  }

  if (status === "authenticated") return null;

  return (
    <AuthLayout title="Sign in" subtitle="Use your mukke account to continue.">
      <form className="flex flex-col gap-4" onSubmit={(event) => void submit(event)}>
        <div className="flex flex-col gap-1.5">
          <label htmlFor="login-username" className="text-sm font-medium">
            Username
          </label>
          <Input
            id="login-username"
            name="username"
            autoComplete="username"
            autoCapitalize="none"
            autoCorrect="off"
            spellCheck={false}
            enterKeyHint="next"
            autoFocus
            required
            value={username}
            onChange={(event) => setUsername(event.target.value)}
          />
        </div>
        <div className="flex flex-col gap-1.5">
          <label htmlFor="login-password" className="text-sm font-medium">
            Password
          </label>
          <PasswordInput
            id="login-password"
            name="password"
            autoComplete="current-password"
            enterKeyHint="go"
            required
            value={password}
            onChange={(event) => setPassword(event.target.value)}
          />
        </div>
        <FormError message={error} />
        <Button type="submit" size="lg" className="w-full" disabled={busy}>
          {busy && <Spinner />}
          Sign in
        </Button>
        <Button
          type="button"
          variant="outline"
          size="lg"
          className="w-full"
          onClick={() => router.history.push("/guest")}
        >
          Continue as guest
        </Button>
      </form>
    </AuthLayout>
  );
}

const PIN_LENGTH = 12;
const KEYPAD_DIGITS = ["1", "2", "3", "4", "5", "6", "7", "8", "9"] as const;

export function GuestPage() {
  const router = useRouter();
  useAuthenticatedRedirect();
  const status = useSession((state) => state.status);
  const searchStr = useRouterState({ select: (state) => state.location.searchStr });
  const [pin, setPin] = useState(() => {
    const initial = new URLSearchParams(searchStr).get("pin");
    return initial !== null && /^\d*$/.test(initial) ? initial.slice(0, PIN_LENGTH) : "";
  });
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function submitPin(value: string) {
    if (busy) return;
    if (value.length !== PIN_LENGTH) {
      setError(`Enter all ${PIN_LENGTH} digits`);
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await guestLogin(value);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Guest login failed");
      setPin("");
      setBusy(false);
    }
  }

  function updatePin(value: string) {
    const digits = value.replace(/\D/g, "").slice(0, PIN_LENGTH);
    setPin(digits);
    setError(null);
    if (digits.length === PIN_LENGTH) void submitPin(digits);
  }

  function pressDigit(digit: string) {
    updatePin(pin + digit);
  }

  function backspace() {
    updatePin(pin.slice(0, -1));
  }

  if (status === "authenticated") return null;

  return (
    <AuthLayout title="Guest access" subtitle={`Enter the ${PIN_LENGTH}-digit PIN to listen.`}>
      <form
        className="flex flex-col gap-4"
        onSubmit={(event) => {
          event.preventDefault();
          void submitPin(pin);
        }}
      >
        <div className="flex flex-col gap-1.5">
          <label htmlFor="guest-pin" className="text-sm font-medium">
            PIN
          </label>
          <Input
            id="guest-pin"
            name="pin"
            inputMode="numeric"
            autoComplete="one-time-code"
            required
            aria-label="PIN"
            placeholder={"0".repeat(PIN_LENGTH)}
            className="text-center h-13 text-xl font-semibold tracking-[0.4em] tabular"
            value={pin}
            onChange={(event) => updatePin(event.target.value)}
          />
        </div>
        <div className="grid grid-cols-3 gap-2" aria-label="Numeric keypad">
          {KEYPAD_DIGITS.map((digit) => (
            <Button key={digit} variant="outline" className="h-14! text-xl" onClick={() => pressDigit(digit)}>
              {digit}
            </Button>
          ))}
          <Button
            variant="ghost"
            className="h-14! text-lg"
            aria-label="Clear PIN"
            disabled={pin.length === 0}
            onClick={() => updatePin("")}
          >
            <X />
          </Button>
          <Button variant="outline" className="h-14! text-xl" onClick={() => pressDigit("0")}>
            0
          </Button>
          <Button
            variant="ghost"
            className="h-14! text-lg"
            aria-label="Delete digit"
            disabled={pin.length === 0}
            onClick={backspace}
          >
            <Delete />
          </Button>
        </div>
        <FormError message={error} />
        <Button type="submit" size="lg" className="w-full" disabled={busy || pin.length !== PIN_LENGTH}>
          {busy && <Spinner />}
          Continue
        </Button>
        <Button
          type="button"
          variant="outline"
          size="lg"
          className="w-full"
          onClick={() => router.history.push("/login")}
        >
          Use username and password
        </Button>
      </form>
    </AuthLayout>
  );
}
