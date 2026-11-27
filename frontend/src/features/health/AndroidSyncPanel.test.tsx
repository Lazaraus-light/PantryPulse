import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { androidApp, isAndroidApp, resetAndroidAppForTests, type AndroidSyncStatus } from "../../services/androidApp";
import { api } from "../../services/api";
import { AndroidSyncPanel } from "./AndroidSyncPanel";

type Handler = (request: Record<string, unknown>) => unknown;

function installFakeApp(handlers: Record<string, Handler>) {
  const sent: Array<Record<string, unknown>> = [];
  const fake = {
    onmessage: null as ((event: { data: string }) => void) | null,
    postMessage(raw: string) {
      const request = JSON.parse(raw) as Record<string, unknown>;
      sent.push(request);
      const handler = handlers[request.action as string];
      queueMicrotask(() => {
        const reply = handler
          ? { id: request.id, ok: true, result: handler(request) }
          : { id: request.id, ok: false, error: "Unknown request." };
        fake.onmessage?.({ data: JSON.stringify(reply) });
      });
    },
    push(event: unknown) {
      fake.onmessage?.({ data: JSON.stringify(event) });
    }
  };
  window.PantryPulseAndroid = fake;
  return { fake, sent };
}

function status(overrides: Partial<AndroidSyncStatus> = {}): AndroidSyncStatus {
  return {
    appVersion: "0.2.0",
    platform: "android",
    androidVersion: "15",
    providerId: "health_connect",
    providerName: "Health Connect",
    availability: "available",
    paired: false,
    tokenId: null,
    permissions: false,
    background: false,
    lastSyncAt: null,
    lastError: null,
    server: "https://192.168.1.50",
    selfSigned: true,
    ...overrides
  };
}

describe("androidApp bridge", () => {
  beforeEach(() => resetAndroidAppForTests());
  afterEach(() => {
    delete window.PantryPulseAndroid;
    vi.restoreAllMocks();
  });

  it("is only available inside the Android app", () => {
    expect(isAndroidApp()).toBe(false);
    installFakeApp({});
    expect(isAndroidApp()).toBe(true);
  });

  it("matches replies to requests and surfaces errors", async () => {
    const { sent } = installFakeApp({ status: () => status({ paired: true }) });

    await expect(androidApp.status()).resolves.toMatchObject({ paired: true });
    await expect(androidApp.syncNow()).rejects.toThrow("Unknown request.");
    expect(sent.map((request) => request.action)).toEqual(["status", "syncNow"]);
  });

  it("turns on sync with a new bridge token for the phone's provider", async () => {
    let current = status();
    const { sent } = installFakeApp({
      status: () => current,
      enableSync: () => {
        current = status({ paired: true, permissions: true, tokenId: "token-id-1", lastSyncAt: "2026-11-27T10:00:00Z" });
        return current;
      }
    });
    const createToken = vi.spyOn(api, "createHealthBridgeToken").mockResolvedValue({
      token: "ppb_secret",
      bridge_token: {
        id: "token-id-1",
        provider_id: "health_connect",
        label: "Health Connect on Android",
        scopes: ["health:samples:write"],
        expires_at: "2027-11-27T00:00:00Z",
        last_used_at: null,
        revoked_at: null,
        created_at: "2026-11-27T00:00:00Z"
      }
    });
    const onChanged = vi.fn().mockResolvedValue(undefined);

    render(<AndroidSyncPanel token="session-token" onChanged={onChanged} onError={vi.fn()} />);
    await userEvent.click(await screen.findByRole("button", { name: /turn on health sync/i }));

    await waitFor(() => expect(screen.getByRole("button", { name: /sync now/i })).toBeInTheDocument());
    expect(createToken).toHaveBeenCalledWith("session-token", {
      provider_id: "health_connect",
      label: "Health Connect on Android",
      expires_in_days: 365
    });
    expect(sent.find((request) => request.action === "enableSync")).toMatchObject({
      token: "ppb_secret",
      tokenId: "token-id-1"
    });
    expect(onChanged).toHaveBeenCalledWith("Health sync turned on for this phone.");
  });

  it("offers to install Health Connect when it is missing", async () => {
    installFakeApp({ status: () => status({ availability: "not_installed" }) });

    render(<AndroidSyncPanel token="session-token" onChanged={vi.fn()} onError={vi.fn()} />);

    expect(await screen.findByRole("button", { name: /install health connect/i })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /turn on health sync/i })).not.toBeInTheDocument();
  });
});
