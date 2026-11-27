import { Camera, Edit3, Keyboard, ScanBarcode, Search } from "lucide-react";
import type { ReactElement } from "react";

export type AddMode = "food" | "barcode" | "nutrition" | "quick" | "manual";

export const addModes: Array<{
  id: AddMode;
  label: string;
  icon: ReactElement;
}> = [
  { id: "food", label: "Food", icon: <Search size={18} /> },
  { id: "barcode", label: "Barcode", icon: <ScanBarcode size={18} /> },
  { id: "nutrition", label: "Nutrition", icon: <Camera size={18} /> },
  { id: "quick", label: "Quick macros", icon: <Keyboard size={18} /> },
  { id: "manual", label: "Manual", icon: <Edit3 size={18} /> }
];

export function AddActions({
  active,
  onSelect
}: {
  active: AddMode;
  onSelect: (mode: AddMode) => void;
}) {
  return (
    <div className="add-action-grid" role="tablist" aria-label="Add food options">
      {addModes.map((mode) => (
        <button
          aria-selected={active === mode.id}
          className={active === mode.id ? "add-action active" : "add-action"}
          key={mode.id}
          onClick={() => onSelect(mode.id)}
          role="tab"
          type="button"
        >
          {mode.icon}
          <span>{mode.label}</span>
        </button>
      ))}
    </div>
  );
}
