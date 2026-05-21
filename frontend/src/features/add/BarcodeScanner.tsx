import { AlertTriangle, Camera, Edit3, FileText, Plus, ScanBarcode, Search } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { FormEvent } from "react";
import { StatusPill } from "../../components/ui";
import { api } from "../../services/api";
import type { BarcodeLookupResponse, Food, FoodDraftPayload } from "../../types";
import { round } from "../../utils/format";
import { DraftFoodFields } from "../ocr/OcrReviewForm";
import {
  defaultMealAmountState,
  isMealAmountValid,
  loggedAtForMealAmount,
  mealAmountActionLabel,
  MealAmountControls,
  type MealAmountBasis,
  type MealAmountState,
  servingMultiplierForAmount
} from "./MealAmountControls";

export function BarcodeScanner({
  defaultLogDate,
  token,
  onLogged,
  onError,
  onManualEntry,
  onNutritionScan
}: {
  defaultLogDate: string;
  token: string;
  onLogged: (loggedDate?: string) => Promise<void>;
  onError: (error: unknown) => void;
  onManualEntry: (barcode: string) => void;
  onNutritionScan: () => void;
}) {
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const controlsRef = useRef<{ stop: () => void } | null>(null);
  const lookupInFlightRef = useRef(false);
  const lastScannedRef = useRef({ text: "", at: 0 });
  const [barcode, setBarcode] = useState("");
  const [lookup, setLookup] = useState<BarcodeLookupResponse | null>(null);
  const [draft, setDraft] = useState<FoodDraftPayload | null>(null);
  const [amount, setAmount] = useState<MealAmountState>(
    defaultMealAmountState(null, { loggedDate: defaultLogDate })
  );
  const [cameraActive, setCameraActive] = useState(false);
  const [cameraError, setCameraError] = useState("");
  const [busy, setBusy] = useState(false);
  const [scannerMessage, setScannerMessage] = useState("");

  useEffect(() => () => stopCamera(), []);

  async function startCamera() {
    if (!videoRef.current) {
      return;
    }
    if (!navigator.mediaDevices?.getUserMedia) {
      setCameraError("Camera scanning is not available in this browser. Enter the barcode manually.");
      setScannerMessage("");
      return;
    }

    setCameraError("");
    setScannerMessage("Opening camera");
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
      setScannerMessage("Point camera at a barcode");
    } catch (error) {
      setCameraActive(false);
      setScannerMessage("");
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

  function handleBarcodeInput(value: string) {
    setBarcode(value);
    setLookup(null);
    setDraft(null);
    setScannerMessage("");
  }

  async function lookupBarcode(nextBarcode = barcode) {
    const cleaned = nextBarcode.trim();
    if (!cleaned || lookupInFlightRef.current) {
      return;
    }
    lookupInFlightRef.current = true;
    setBusy(true);
    setCameraError("");
    setLookup(null);
    setDraft(null);
    setScannerMessage("Checking barcode");
    try {
      const response = await api.lookupBarcode(token, cleaned);
      setLookup(response);
      setDraft(response.draft ?? null);
      setAmount(defaultMealAmountState(response.food ?? response.draft, { loggedDate: defaultLogDate }));
      setScannerMessage(response.message);
    } catch (error) {
      onError(error);
      setScannerMessage("");
    } finally {
      lookupInFlightRef.current = false;
      setBusy(false);
    }
  }

  async function submitLookup(event: FormEvent) {
    event.preventDefault();
    await lookupBarcode();
  }

  async function logLocalFood(food: Food) {
    if (!isMealAmountValid(food, amount)) {
      return;
    }
    setBusy(true);
    try {
      await api.createMealLog(token, {
        food_id: food.id,
        meal_type: amount.mealType,
        serving_multiplier: servingMultiplierForAmount(food, amount),
        logged_at: loggedAtForMealAmount(amount),
        pull_from_pantry: true
      });
      await onLogged(amount.loggedDate);
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function saveDraftAndLog() {
    if (!draft) {
      return;
    }
    setBusy(true);
    try {
      const food = await api.createFood(token, draft);
      await logLocalFood(food);
    } catch (error) {
      onError(error);
      setBusy(false);
    }
  }

  const noMatch = lookup && !lookup.food && !draft;

  return (
    <section className="view-stack">
      <section className="panel nested-panel">
        <div className="section-heading">
          <h2>Barcode scan</h2>
          <StatusPill label="no AI" tone="good" icon={<ScanBarcode size={14} />} />
        </div>
        <div className="scanner-frame">
          <video ref={videoRef} muted playsInline />
        </div>
        <div className="scan-actions">
          <button className="primary-button" disabled={busy || cameraActive} onClick={startCamera} type="button">
            <Camera size={18} />
            Scan and apply
          </button>
          <button className="icon-button" disabled={!cameraActive} onClick={stopCamera} type="button" aria-label="Stop camera">
            <Camera size={18} />
          </button>
        </div>
        {scannerMessage ? <p className="empty-state">{scannerMessage}</p> : null}
        {cameraError ? (
          <div className="inline-alert">
            <AlertTriangle size={18} />
            <span>{cameraError}</span>
          </div>
        ) : null}
      </section>

      <section className="panel nested-panel">
        <form className="form-grid" onSubmit={submitLookup}>
          <label>
            Barcode
            <input value={barcode} onChange={(event) => handleBarcodeInput(event.target.value)} inputMode="numeric" />
          </label>
          <button className="primary-button" disabled={busy || !barcode.trim()} type="submit">
            <Search size={18} />
            Apply barcode
          </button>
        </form>
      </section>

      {lookup?.food ? (
        <section className="panel nested-panel">
          <div className="section-heading">
            <h2>{lookup.food.name}</h2>
            <StatusPill label={lookup.source} tone="accent" />
          </div>
          <p className="empty-state">
            {round(lookup.food.calories_per_serving)} kcal · {round(lookup.food.protein_g)}p / {round(lookup.food.carbs_g)}c / {round(lookup.food.fat_g)}f per {round(lookup.food.serving_size_amount)} {lookup.food.serving_size_unit}
          </p>
          <MealAmountControls food={lookup.food} value={amount} onChange={setAmount} />
          <button
            className="primary-button"
            disabled={busy || !isMealAmountValid(lookup.food, amount)}
            onClick={() => logLocalFood(lookup.food!)}
            type="button"
          >
            <Plus size={18} />
            {mealAmountActionLabel(amount, "Add")}
          </button>
        </section>
      ) : null}

      {draft ? (
        <section className="panel nested-panel">
          <div className="section-heading">
            <h2>Import preview</h2>
            <StatusPill label={lookup?.source ?? "draft"} tone="warn" />
          </div>
          <DraftFoodFields value={draft} onChange={setDraft} />
          <MealAmountControls food={draftToAmountBasis(draft)} value={amount} onChange={setAmount} />
          <button
            className="primary-button"
            disabled={busy || !isMealAmountValid(draftToAmountBasis(draft), amount)}
            onClick={saveDraftAndLog}
            type="button"
          >
            <Plus size={18} />
            Save and {mealAmountActionLabel(amount, "add").toLowerCase()}
          </button>
        </section>
      ) : null}

      {noMatch ? (
        <section className="panel nested-panel">
          <div className="section-heading">
            <h2>No match found</h2>
            <StatusPill label="review needed" tone="warn" />
          </div>
          <p className="empty-state">{lookup.message}</p>
          <div className="fallback-actions">
            <button className="primary-button" onClick={() => onManualEntry(barcode)} type="button">
              <Edit3 size={18} />
              Manual entry
            </button>
            <button className="secondary-button" onClick={onNutritionScan} type="button">
              <FileText size={18} />
              Nutrition scan
            </button>
          </div>
        </section>
      ) : null}
    </section>
  );
}

function messageForCameraError(error: unknown) {
  if (error instanceof DOMException) {
    if (error.name === "NotAllowedError") {
      return "Camera permission was denied. Enter the barcode manually or use nutrition scan.";
    }
    if (error.name === "NotFoundError") {
      return "No camera was found. Enter the barcode manually or use nutrition scan.";
    }
    if (error.name === "NotReadableError") {
      return "The camera is already in use. Close the other app or enter the barcode manually.";
    }
  }
  return "Camera scanning could not start. Enter the barcode manually or use nutrition scan.";
}

function draftToAmountBasis(draft: FoodDraftPayload): MealAmountBasis {
  return {
    serving_size_amount: draft.serving_size_amount,
    serving_size_unit: draft.serving_size_unit,
    calories_per_serving: draft.calories_per_serving,
    protein_g: draft.protein_g,
    carbs_g: draft.carbs_g,
    fat_g: draft.fat_g,
    fiber_g: draft.fiber_g ?? 0
  };
}
