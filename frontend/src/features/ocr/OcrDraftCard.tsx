import type { FoodEntryDraft } from "../../types";

export function OcrDraftCard({
  active,
  draft,
  onSelect
}: {
  active: boolean;
  draft: FoodEntryDraft;
  onSelect: (draft: FoodEntryDraft) => void;
}) {
  return (
    <button
      className={active ? "draft-chip active" : "draft-chip"}
      onClick={() => onSelect(draft)}
      type="button"
    >
      <strong>{draft.parsed_food.name}</strong>
      <span>{draft.source} · {draft.status}</span>
    </button>
  );
}
