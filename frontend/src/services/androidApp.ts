// Bridge to the PantryPulse Android app. When the web app runs inside the
// Android app, the app injects `window.PantryPulseAndroid` (only for pages
// from the server the app is connected to). Requests are JSON messages with an
// `id`; the app replies with the same `id`, and may also push `status` events.

export type AndroidSyncStatus = {
  appVersion: string;
  platform: "android";
  androidVersion: string;
  providerId: string;
  providerName: string;
  availability: "available" | "not_installed" | "needs_update" | "unsupported";
  paired: boolean;
  tokenId: string | null;
  permissions: boolean;
  background: boolean;
  lastSyncAt: string | null;
  lastError: string | null;
  server: string;
  selfSigned: boolean;
};

type AndroidMessageEvent = { data: string };

type AndroidPort = {
  postMessage(message: string): void;
  addEventListener?(type: "message", listener: (event: AndroidMessageEvent) => void): void;
  onmessage?: ((event: AndroidMessageEvent) => void) | null;
};

declare global {
  interface Window {
    PantryPulseAndroid?: AndroidPort;
  }
}

type Pending = {
  resolve: (value: unknown) => void;
  reject: (error: Error) => void;
};

const pending = new Map<string, Pending>();
const statusListeners = new Set<(status: AndroidSyncStatus) => void>();
let attachedPort: AndroidPort | null = null;
let nextId = 1;

function port(): AndroidPort | null {
  return typeof window === "undefined" ? null : window.PantryPulseAndroid ?? null;
}

export function isAndroidApp(): boolean {
  return port() !== null;
}

function handleMessage(event: AndroidMessageEvent) {
  let message: { id?: string; ok?: boolean; result?: unknown; error?: string; event?: string };
  try {
    message = JSON.parse(event.data);
  } catch {
    return;
  }

  if (message.event === "status" && message.result) {
    statusListeners.forEach((listener) => listener(message.result as AndroidSyncStatus));
    return;
  }

  const request = message.id ? pending.get(message.id) : undefined;
  if (!request || !message.id) {
    return;
  }
  pending.delete(message.id);
  if (message.ok) {
    request.resolve(message.result);
  } else {
    request.reject(new Error(message.error || "The PantryPulse app couldn't do that."));
  }
}

function attach(target: AndroidPort) {
  if (attachedPort === target) {
    return;
  }
  attachedPort = target;
  if (typeof target.addEventListener === "function") {
    target.addEventListener("message", handleMessage);
  } else {
    target.onmessage = handleMessage;
  }
}

function request<T>(action: string, params: Record<string, unknown> = {}): Promise<T> {
  const target = port();
  if (!target) {
    return Promise.reject(new Error("Not running in the PantryPulse Android app."));
  }
  attach(target);
  const id = String(nextId++);
  return new Promise<T>((resolve, reject) => {
    pending.set(id, { resolve: resolve as (value: unknown) => void, reject });
    target.postMessage(JSON.stringify({ id, action, ...params }));
  });
}

export function onAndroidStatus(listener: (status: AndroidSyncStatus) => void): () => void {
  const target = port();
  if (target) {
    attach(target);
  }
  statusListeners.add(listener);
  return () => statusListeners.delete(listener);
}

export const androidApp = {
  status: () => request<AndroidSyncStatus>("status"),
  enableSync: (token: string, tokenId: string) =>
    request<AndroidSyncStatus>("enableSync", { token, tokenId }),
  requestPermissions: () => request<AndroidSyncStatus>("requestPermissions"),
  installHealthApp: () => request<Record<string, never>>("installHealthApp"),
  syncNow: () => request<AndroidSyncStatus>("syncNow"),
  disableSync: () => request<{ tokenId: string | null }>("disableSync"),
  changeServer: () => request<Record<string, never>>("changeServer"),
  saveFile: (name: string, mimeType: string, content: string) =>
    request<{ saved: boolean }>("saveFile", { name, mimeType, content })
};

/** Test helper: forget the attached port and pending requests. */
export function resetAndroidAppForTests() {
  pending.clear();
  statusListeners.clear();
  attachedPort = null;
  nextId = 1;
}
