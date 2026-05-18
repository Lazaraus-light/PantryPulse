import { AlertTriangle, Camera, Plus, ScanBarcode, Search } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { FormEvent } from "react";
import { StatusPill } from "../../components/ui";
import { api } from "../../services/api";
import type { BarcodeLookupResponse, Food, FoodDraftPayload } from "../../types";
import { round } from "../../utils/format";

export function FoodBarcodePicker({
  token,
  actionLabel,
  onDraft,
  onError,
  onFood
}: {
  token: string;
  actionLabel: string;
  onDraft: (draft: FoodDraftPayload) => Promise<void>;
  onError: (error: unknown) => void;
  onFood: (food: Food) => Promise<void>;
}) {
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const controlsRef = useRef<{ stop: () => void } | null>(null);
  const lookupInFlightRef = useRef(false);
  const lastScannedRef = useRef({ text: "", at: 0 });
  const [barcode, setBarcode] = useState("");
  const [lookup, setLookup] = useState<BarcodeLookupResponse | null>(null);
  const [busy, setBusy] = useState(false);
  const [cameraActive, setCameraActive] = useState(false);
  const [cameraError, setCameraError] = useState("");
  const [message, setMessage] = useState("");

  useEffect(() => () => stopCamera(), []);

  async function startCamera() {
    if (!videoRef.current) {
      return;
    }
    if (!navigator.mediaDevices?.getUserMedia) {
      setCameraError("Camera scanning is not available in this browser.");
      return;
    }

    setCameraError("");
    setMessage("Opening camera");
    setCameraActive(true);
    try {
      const { BrowserMultiFormatReader } = await import("@zxing/browser");
      const reader = new BrowserMultiFormatReader();
      controlsRef.current = await reader.decodeFromVideoDevice(
        undefined,
        videoRef.current,
        (result) => {
          const text = result?.getText();
          if (!text || shouldIgnoreDuplicate(text)) {
            return;
          }
          void handleDetectedBarcode(text);
        }
      );
      setMessage("Point camera at a barcode");
    } catch (error) {
      setCameraActive(false);
      setMessage("");
      setCameraError(messageForCameraError(error));
    }
  }

  function stopCamera() {
    controlsRef.current?.stop();
    controlsRef.current = null;
    setCameraActive(false);
  }

  function shouldIgnoreDuplicate(text: string) {
    const now = Date.now();
    const last = lastScannedRef.current;
    if (text === last.text && now - last.at < 3000) {
      return true;
    }
    lastScannedRef.current = { text, at: now };
    return false;
  }

  async function handleDetectedBarcode(text: string) {
    setBarcode(text);
    stopCamera();
    await lookupBarcode(text);
  }

  async function lookupBarcode(nextBarcode = barcode) {
    const cleaned = nextBarcode.trim();
    if (!cleaned || lookupInFlightRef.current) {
      return;
    }
    lookupInFlightRef.current = true;
    setBusy(true);
    setLookup(null);
    setCameraError("");
    setMessage("Checking barcode");
    try {
      const response = await api.lookupBarcode(token, cleaned);
      setLookup(response);
      setMessage(response.message);
    } catch (error) {
      onError(error);
      setMessage("");
    } finally {
      lookupInFlightRef.current = false;
      setBusy(false);
    }
  }

  async function submitLookup(event: FormEvent) {
    event.preventDefault();
    await lookupBarcode();
  }

  async function applyFood(food: Food) {
    setBusy(true);
    try {
      await onFood(food);
      setLookup(null);
      setBarcode("");
      setMessage("");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function applyDraft(draft: FoodDraftPayload) {
    setBusy(true);
    try {
      await onDraft(draft);
      setLookup(null);
      setBarcode("");
      setMessage("");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="panel nested-panel">
      <div className="section-heading">
        <h2>Barcode scan</h2>
        <StatusPill label="camera" tone="neutral" icon={<ScanBarcode size={14} />} />
      </div>
      <div className="scanner-frame compact-scanner">
        <video ref={videoRef} muted playsInline />
      </div>
      <div className="scan-actions">
        <button className="primary-button" disabled={busy || cameraActive} onClick={startCamera} type="button">
          <Camera size={18} />
          Scan barcode
        </button>
        <button className="icon-button" disabled={!cameraActive} onClick={stopCamera} type="button" aria-label="Stop camera">
          <Camera size={18} />
        </button>
      </div>
      <form className="form-grid" onSubmit={submitLookup}>
        <label>
          Barcode
          <input
            inputMode="numeric"
            value={barcode}
            onChange={(event) => {
              setBarcode(event.target.value);
              setLookup(null);
              setMessage("");
            }}
          />
        </label>
        <button className="secondary-button settings-action" disabled={busy || !barcode.trim()} type="submit">
          <Search size={18} />
          Apply barcode
        </button>
      </form>
      {message ? <p className="empty-state">{message}</p> : null}
      {cameraError ? (
        <div className="inline-alert">
          <AlertTriangle size={18} />
          <span>{cameraError}</span>
        </div>
      ) : null}

      {lookup?.food ? (
        <div className="scan-result">
          <strong>{lookup.food.name}</strong>
          <span>
            {round(lookup.food.calories_per_serving)} kcal per {round(lookup.food.serving_size_amount)} {lookup.food.serving_size_unit}
          </span>
          <button className="primary-button" disabled={busy} onClick={() => void applyFood(lookup.food!)} type="button">
            <Plus size={18} />
            {actionLabel}
          </button>
        </div>
      ) : null}

      {lookup?.draft ? (
        <div className="scan-result">
          <strong>{lookup.draft.name}</strong>
          <span>
            {round(lookup.draft.calories_per_serving)} kcal per {round(lookup.draft.serving_size_amount)} {lookup.draft.serving_size_unit}
          </span>
          <button className="primary-button" disabled={busy} onClick={() => void applyDraft(lookup.draft!)} type="button">
            <Plus size={18} />
            Save food and {actionLabel.toLowerCase()}
          </button>
        </div>
      ) : null}
    </section>
  );
}

function messageForCameraError(error: unknown) {
  if (error instanceof DOMException) {
    if (error.name === "NotAllowedError") {
      return "Camera permission was denied.";
    }
    if (error.name === "NotFoundError") {
      return "No camera was found.";
    }
    if (error.name === "NotReadableError") {
      return "The camera is already in use.";
    }
  }
  return "Camera scanning could not start.";
}
