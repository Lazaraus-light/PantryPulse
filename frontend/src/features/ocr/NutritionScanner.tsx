import { Camera, FileText } from "lucide-react";
import { useMemo, useState } from "react";
import type { FormEvent } from "react";
import { StatusPill } from "../../components/ui";
import { api } from "../../services/api";
import type { FoodEntryDraft, Household } from "../../types";
import { OcrDraftCard } from "./OcrDraftCard";
import { OcrReviewForm } from "./OcrReviewForm";

export function NutritionScanner({
  drafts,
  households,
  token,
  onChanged,
  onError
}: {
  drafts: FoodEntryDraft[];
  households: Household[];
  token: string;
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [rawText, setRawText] = useState("");
  const [selectedDraft, setSelectedDraft] = useState<FoodEntryDraft | null>(drafts[0] ?? null);
  const [ocrProgress, setOcrProgress] = useState("");
  const [busy, setBusy] = useState(false);

  const pendingDrafts = useMemo(
    () => drafts.filter((draft) => draft.status === "pending"),
    [drafts]
  );

  async function readImage(file: File) {
    setBusy(true);
    setOcrProgress("Reading label");
    try {
      const Tesseract = await import("tesseract.js");
      const result = await Tesseract.recognize(file, "eng", {
        logger: (event) => {
          if (event.status) {
            setOcrProgress(`${event.status} ${Math.round((event.progress ?? 0) * 100)}%`);
          }
        }
      });
      setRawText(result.data.text.trim());
      setOcrProgress("Review extracted text");
    } catch (error) {
      onError(error);
      setOcrProgress("");
    } finally {
      setBusy(false);
    }
  }

  async function createDraft(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    try {
      const draft = await api.createOcrDraft(token, { raw_text: rawText });
      setSelectedDraft(draft);
      setRawText("");
      setOcrProgress("");
      await onChanged("OCR draft created for review.");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="view-stack">
      <section className="panel nested-panel">
        <div className="section-heading">
          <h2>Nutrition label scan</h2>
          <StatusPill label="OCR only" tone="good" icon={<Camera size={14} />} />
        </div>
        <div className="form-grid">
          <label>
            Label image
            <input
              accept="image/*"
              capture="environment"
              disabled={busy}
              onChange={(event) => {
                const file = event.target.files?.[0];
                if (file) {
                  void readImage(file);
                }
              }}
              type="file"
            />
          </label>
          {ocrProgress ? <p className="empty-state">{ocrProgress}</p> : null}
        </div>
      </section>

      <section className="panel nested-panel">
        <div className="section-heading">
          <h2>Extracted text</h2>
          <FileText size={20} />
        </div>
        <form className="form-grid" onSubmit={createDraft}>
          <label>
            OCR text
            <textarea value={rawText} onChange={(event) => setRawText(event.target.value)} rows={7} required />
          </label>
          <button className="primary-button" disabled={busy || !rawText.trim()} type="submit">
            <Camera size={18} />
            Create review draft
          </button>
        </form>
      </section>

      <section className="panel nested-panel">
        <div className="section-heading">
          <h2>Pending drafts</h2>
          <span>{pendingDrafts.length}</span>
        </div>
        <div className="draft-list">
          {pendingDrafts.length === 0 ? (
            <p className="empty-state">No nutrition drafts pending review.</p>
          ) : (
            pendingDrafts.map((draft) => (
              <OcrDraftCard
                active={selectedDraft?.id === draft.id}
                draft={draft}
                key={draft.id}
                onSelect={setSelectedDraft}
              />
            ))
          )}
        </div>
      </section>

      {selectedDraft ? (
        <OcrReviewForm
          draft={selectedDraft}
          households={households}
          token={token}
          onChanged={onChanged}
          onError={onError}
        />
      ) : null}
    </section>
  );
}
