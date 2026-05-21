import { BarcodeFormat, EncodeHintType, QRCodeWriter } from "@zxing/library";
import { Copy, Plus, Smartphone, Trash2 } from "lucide-react";
import { FormEvent, useEffect, useMemo, useState } from "react";
import { api } from "../../services/api";
import type { HealthBridgeToken, HealthProvider } from "../../types";
import { confirmAction } from "../../utils/confirm";

const PAIRING_PAYLOAD_TYPE = "pantrypulse.health_bridge.v1";

type CreatedBridgePairing = {
  label: string;
  providerId: string;
  baseUrl: string;
  payload: string;
};

type QrMatrix = {
  width: number;
  height: number;
  cells: Array<{ x: number; y: number }>;
};

function defaultBridgeBaseUrl() {
  return window.location.origin;
}

function normalizeBaseUrl(value: string) {
  return value.trim().replace(/\/+$/, "");
}

function createPairingPayload(baseUrl: string, providerId: string, token: string) {
  return JSON.stringify({
    type: PAIRING_PAYLOAD_TYPE,
    base_url: normalizeBaseUrl(baseUrl),
    provider_id: providerId,
    token
  });
}

function createQrMatrix(payload: string): QrMatrix {
  const hints = new Map<EncodeHintType, string | number>([
    [EncodeHintType.CHARACTER_SET, "UTF-8"],
    [EncodeHintType.MARGIN, 1]
  ]);
  const matrix = new QRCodeWriter().encode(payload, BarcodeFormat.QR_CODE, 168, 168, hints);
  const cells: QrMatrix["cells"] = [];
  const width = matrix.getWidth();
  const height = matrix.getHeight();

  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      if (matrix.get(x, y)) {
        cells.push({ x, y });
      }
    }
  }

  return { width, height, cells };
}

function defaultLabelForProvider(provider?: HealthProvider) {
  return provider ? `${provider.display_name} phone` : "Health bridge phone";
}

export function HealthBridgeTokensView({
  healthProviders,
  token,
  onChanged,
  onError
}: {
  healthProviders: HealthProvider[];
  token: string;
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const bridgeProviders = useMemo(
    () => healthProviders.filter((provider) => provider.connection_mode.includes("bridge") && provider.enabled),
    [healthProviders]
  );
  const [tokens, setTokens] = useState<HealthBridgeToken[]>([]);
  const [providerId, setProviderId] = useState("samsung_health");
  const [label, setLabel] = useState("Samsung Health phone");
  const [labelTouched, setLabelTouched] = useState(false);
  const [bridgeBaseUrl, setBridgeBaseUrl] = useState(defaultBridgeBaseUrl);
  const [expiresInDays, setExpiresInDays] = useState(180);
  const [createdPairing, setCreatedPairing] = useState<CreatedBridgePairing | null>(null);
  const [loading, setLoading] = useState(false);
  const createdQrMatrix = useMemo(
    () => (createdPairing ? createQrMatrix(createdPairing.payload) : null),
    [createdPairing]
  );

  useEffect(() => {
    if (bridgeProviders.length > 0 && !bridgeProviders.some((provider) => provider.id === providerId)) {
      const nextProvider = bridgeProviders[0];
      setProviderId(nextProvider.id);
      if (!labelTouched) {
        setLabel(defaultLabelForProvider(nextProvider));
      }
    }
  }, [bridgeProviders, labelTouched, providerId]);

  useEffect(() => {
    void loadTokens();
  }, [token]);

  async function loadTokens() {
    try {
      setTokens(await api.healthBridgeTokens(token));
    } catch (error) {
      onError(error);
    }
  }

  async function createToken(event: FormEvent) {
    event.preventDefault();
    setLoading(true);
    try {
      const response = await api.createHealthBridgeToken(token, {
        provider_id: providerId,
        label,
        expires_in_days: expiresInDays
      });
      const pairingBaseUrl = normalizeBaseUrl(bridgeBaseUrl);
      const responseProviderId = response.bridge_token.provider_id;
      setCreatedPairing({
        label: response.bridge_token.label,
        providerId: responseProviderId,
        baseUrl: pairingBaseUrl,
        payload: createPairingPayload(pairingBaseUrl, responseProviderId, response.token)
      });
      setTokens((current) => [response.bridge_token, ...current]);
      await onChanged("Health bridge token created.");
    } catch (error) {
      onError(error);
    } finally {
      setLoading(false);
    }
  }

  async function revokeToken(tokenId: string) {
    if (!confirmAction("Revoke this health bridge token?")) {
      return;
    }
    try {
      await api.revokeHealthBridgeToken(token, tokenId);
      setTokens((current) =>
        current.map((item) =>
          item.id === tokenId ? { ...item, revoked_at: new Date().toISOString() } : item
        )
      );
      await onChanged("Health bridge token revoked.");
    } catch (error) {
      onError(error);
    }
  }

  async function copyCreatedPairing() {
    if (!createdPairing || !navigator.clipboard) {
      return;
    }
    await navigator.clipboard.writeText(createdPairing.payload);
    await onChanged("Health bridge pairing payload copied.");
  }

  return (
    <section className="panel">
      <div className="section-heading">
        <h2>Health Devices</h2>
        <Smartphone size={20} />
      </div>

      <form className="form-grid" onSubmit={createToken}>
        <label>
          Provider
          <select
            value={providerId}
            onChange={(event) => {
              const nextProviderId = event.target.value;
              const nextProvider = bridgeProviders.find((provider) => provider.id === nextProviderId);
              setProviderId(nextProviderId);
              if (!labelTouched) {
                setLabel(defaultLabelForProvider(nextProvider));
              }
            }}
          >
            {bridgeProviders.map((provider) => (
              <option key={provider.id} value={provider.id}>
                {provider.display_name}
              </option>
            ))}
          </select>
        </label>
        <label>
          Label
          <input
            value={label}
            onChange={(event) => {
              setLabelTouched(true);
              setLabel(event.target.value);
            }}
            required
          />
        </label>
        <label>
          Backend URL
          <input
            inputMode="url"
            value={bridgeBaseUrl}
            onChange={(event) => setBridgeBaseUrl(event.target.value)}
            required
          />
        </label>
        <label>
          Expires in days
          <input
            min="1"
            max="365"
            type="number"
            value={expiresInDays}
            onChange={(event) => setExpiresInDays(Number(event.target.value))}
          />
        </label>
        <button className="primary-button" disabled={loading || bridgeProviders.length === 0} type="submit">
          <Plus size={18} />
          Create token
        </button>
      </form>

      {createdPairing && createdQrMatrix ? (
        <div className="bridge-pairing-output">
          <div className="bridge-pairing-qr-shell" aria-label={`${createdPairing.label} pairing QR code`}>
            <svg
              className="bridge-pairing-qr"
              role="img"
              viewBox={`0 0 ${createdQrMatrix.width} ${createdQrMatrix.height}`}
            >
              <rect fill="#fff" height={createdQrMatrix.height} width={createdQrMatrix.width} x="0" y="0" />
              {createdQrMatrix.cells.map((cell) => (
                <rect fill="#000" height="1" key={`${cell.x}-${cell.y}`} width="1" x={cell.x} y={cell.y} />
              ))}
            </svg>
          </div>
          <div className="bridge-pairing-details">
            <div>
              <strong>{createdPairing.label}</strong>
              <span>
                {createdPairing.providerId} / {createdPairing.baseUrl}
              </span>
            </div>
            <textarea aria-label="Bridge pairing payload" readOnly rows={4} value={createdPairing.payload} />
            <button className="secondary-button compact-button" onClick={() => void copyCreatedPairing()} type="button">
              <Copy size={16} />
              Copy pairing
            </button>
          </div>
        </div>
      ) : null}

      <div className="provider-grid bridge-token-list">
        {tokens.length === 0 ? <p className="empty-state">No health bridge tokens.</p> : null}
        {tokens.map((item) => (
          <div className="provider-row" key={item.id}>
            <div>
              <strong>{item.label}</strong>
              <span>
                {item.provider_id} / expires {new Date(item.expires_at).toLocaleDateString()}
              </span>
              <span>
                {item.revoked_at
                  ? "revoked"
                  : item.last_used_at
                    ? `last used ${new Date(item.last_used_at).toLocaleString()}`
                    : "unused"}
              </span>
            </div>
            {item.revoked_at ? (
              <span className="status-pill">revoked</span>
            ) : (
              <button
                aria-label={`Revoke ${item.label}`}
                className="icon-button danger"
                onClick={() => void revokeToken(item.id)}
                type="button"
              >
                <Trash2 size={18} />
              </button>
            )}
          </div>
        ))}
      </div>
    </section>
  );
}
