import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "./api";

function mockFetch() {
  const fetchMock = vi.fn(async (_url: string, _init: RequestInit) => new Response("{}"));
  vi.stubGlobal("fetch", fetchMock);
  return fetchMock;
}

describe("sending health data", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("sends the SHA-256 hash of exactly the body it uploads", async () => {
    const fetchMock = mockFetch();

    await api.createHealthSample("token", { kind: "weight", value: 71.5, metadata: { note: "før frokost" } });

    const [, init] = fetchMock.mock.calls[0];
    expect(init.body).toBe('{"kind":"weight","value":71.5,"metadata":{"note":"før frokost"}}');
    const headers = init.headers as Headers;
    // Computed with `openssl dgst -sha256 -binary | base64`.
    expect(headers.get("Content-Digest")).toBe("sha-256=:KEllw8zForbPL/jtpoabLuXhwjPVwryVtsq8ycvEcr8=:");
    expect(headers.get("Content-Type")).toBe("application/json");
  });

  it("sends nothing over an unencrypted connection", async () => {
    const fetchMock = mockFetch();
    vi.stubGlobal("isSecureContext", false);

    await expect(api.createHealthSample("token", { kind: "steps", value: 1 })).rejects.toThrow("secure connection");
    await expect(api.updateProfile("token", { weight_kg: 71.5 })).rejects.toThrow("secure connection");
    await expect(api.importAccount("token", { export: {} })).rejects.toThrow("secure connection");
    expect(fetchMock).not.toHaveBeenCalled();
  });
});
