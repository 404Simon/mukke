import createClient, { type Middleware } from "openapi-fetch";
import type { paths } from "./schema";

export type { components, paths } from "./schema";

export const ERROR_CODES = [
  "bad_request",
  "unauthorized",
  "forbidden",
  "not_found",
  "conflict",
  "rate_limited",
  "payload_too_large",
  "not_implemented",
  "internal",
] as const;

export type ErrorCode = (typeof ERROR_CODES)[number];

export class ApiError extends Error {
  readonly status: number;
  readonly code: ErrorCode;

  constructor(status: number, code: ErrorCode, message: string) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.code = code;
  }
}

type UnauthorizedHandler = () => void;
const unauthorizedHandlers = new Set<UnauthorizedHandler>();

export function onUnauthorized(handler: UnauthorizedHandler): () => void {
  unauthorizedHandlers.add(handler);
  return () => {
    unauthorizedHandlers.delete(handler);
  };
}

function notifyUnauthorized() {
  for (const handler of Array.from(unauthorizedHandlers)) handler();
}

function statusCode(status: number): ErrorCode {
  switch (status) {
    case 400:
      return "bad_request";
    case 401:
      return "unauthorized";
    case 403:
      return "forbidden";
    case 404:
      return "not_found";
    case 409:
      return "conflict";
    case 413:
      return "payload_too_large";
    case 429:
      return "rate_limited";
    case 501:
      return "not_implemented";
    default:
      return "internal";
  }
}

function isErrorBody(value: unknown): value is { error: { code: ErrorCode; message: string } } {
  if (typeof value !== "object" || value === null || !("error" in value)) return false;
  const detail = (value as { error: unknown }).error;
  if (typeof detail !== "object" || detail === null) return false;
  const code = (detail as { code?: unknown }).code;
  const message = (detail as { message?: unknown }).message;
  return (
    typeof code === "string" &&
    (ERROR_CODES as readonly string[]).includes(code) &&
    typeof message === "string"
  );
}

export function toApiError(error: unknown, response: Response): ApiError {
  if (isErrorBody(error)) {
    return new ApiError(response.status, error.error.code, error.error.message);
  }
  const message =
    response.statusText.length > 0 ? response.statusText : `Request failed with ${response.status}`;
  return new ApiError(response.status, statusCode(response.status), message);
}

const middleware: Middleware = {
  onRequest({ request }) {
    request.headers.set("X-Mukke", "1");
    if (request.method !== "GET") return request;
    const path = new URL(request.url, "http://localhost").pathname;
    const slow = path.endsWith("/api/v1/sync") || path.includes("/api/v1/ingest/");
    const timeout = AbortSignal.timeout(slow ? 30_000 : 8_000);
    const signal =
      typeof AbortSignal.any === "function" ? AbortSignal.any([request.signal, timeout]) : timeout;
    return new Request(request, { signal });
  },
  onResponse({ request, response }) {
    if (response.status === 401) {
      const path = new URL(request.url, "http://localhost").pathname;
      if (!path.endsWith("/auth/me")) notifyUnauthorized();
    }
    return response;
  },
};

export const api = createClient<paths>({
  baseUrl: "",
  headers: { "X-Mukke": "1" },
});
api.use(middleware);

export interface FetchResult<T> {
  data?: T;
  error?: unknown;
  response: Response;
}

export async function unwrap<T>(result: Promise<FetchResult<T>> | FetchResult<T>): Promise<T> {
  const resolved = await result;
  if (!resolved.response.ok || resolved.error !== undefined) {
    throw toApiError(resolved.error, resolved.response);
  }
  return resolved.data as T;
}

export async function readError(response: Response): Promise<ApiError> {
  let body: unknown;
  try {
    body = await response.json();
  } catch {
    body = undefined;
  }
  return toApiError(body, response);
}
