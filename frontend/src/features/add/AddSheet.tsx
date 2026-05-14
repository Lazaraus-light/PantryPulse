import { Search } from "lucide-react";
import { useMemo, useState } from "react";
import { api } from "../../services/api";
import type { AiStatus, Food, FoodEntryDraft, Household } from "../../types";
import { AddActions, type AddMode } from "./AddActions";
import { BarcodeScanner } from "./BarcodeScanner";
import { FavoriteFoods } from "./FavoriteFoods";
import { ManualFoodForm } from "./ManualFoodForm";
import { NutritionScanner } from "./NutritionScanner";
import { QuickAddForm } from "./QuickAddForm";
import { RecentFoods } from "./RecentFoods";

export function AddSheet({
  aiStatus,
  drafts,
  foods,
  households,
  token,
  onLogged,
  onChanged,
  onError
}: {
  aiStatus: AiStatus | null;
  drafts: FoodEntryDraft[];
  foods: Food[];
  households: Household[];
  token: string;
  onLogged: () => Promise<void>;
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [mode, setMode] = useState<AddMode>("search");
  const [query, setQuery] = useState("");
  const [selectedFoodId, setSelectedFoodId] = useState("");
  const [manualBarcode, setManualBarcode] = useState("");

  const filteredFoods = useMemo(() => {
    const term = query.trim().toLowerCase();
    if (!term) {
      return foods;
    }
    return foods.filter((food) =>
      [food.name, food.brand, food.barcode]
        .filter(Boolean)
        .some((value) => value!.toLowerCase().includes(term))
    );
  }, [foods, query]);

  function pickFood(foodId: string) {
    setSelectedFoodId(foodId);
    setMode("quick");
  }

  function openManualEntry(barcode = "") {
    setManualBarcode(barcode);
    setMode("manual");
  }

  async function toggleFavorite(food: Food) {
    try {
      await api.setFoodFavorite(token, food.id, !food.is_favorite);
      await onChanged(food.is_favorite ? "Removed from favorites." : "Added to favorites.");
    } catch (error) {
      onError(error);
    }
  }

  return (
    <section className="view-stack add-sheet">
      <section className="panel">
        <div className="section-heading">
          <h2>Quick add</h2>
          <span>{aiStatus?.enabled ? "AI assist available" : "OCR enabled without AI"}</span>
        </div>
        <AddActions active={mode} onSelect={setMode} />
      </section>

      {mode === "search" ? (
        <section className="panel">
          <div className="section-heading">
            <h2>Search foods</h2>
            <Search size={20} />
          </div>
          <label>
            Search
            <input value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Food, brand, barcode" />
          </label>
          <div className="stacked-list">
            <RecentFoods foods={filteredFoods} onPick={pickFood} onToggleFavorite={toggleFavorite} />
          </div>
        </section>
      ) : null}

      {mode === "recent" ? (
        <section className="panel">
          <div className="section-heading">
            <h2>Recent foods</h2>
            <span>{foods.length}</span>
          </div>
          <RecentFoods foods={foods} onPick={pickFood} onToggleFavorite={toggleFavorite} />
        </section>
      ) : null}

      {mode === "favorites" ? (
        <section className="panel">
          <FavoriteFoods foods={foods} onPick={pickFood} onToggleFavorite={toggleFavorite} />
        </section>
      ) : null}

      {mode === "barcode" ? (
        <BarcodeScanner
          token={token}
          onLogged={onLogged}
          onError={onError}
          onManualEntry={openManualEntry}
          onNutritionScan={() => setMode("nutrition")}
        />
      ) : null}

      {mode === "nutrition" ? (
        <NutritionScanner
          drafts={drafts}
          households={households}
          token={token}
          onChanged={onChanged}
          onError={onError}
        />
      ) : null}

      {mode === "quick" ? (
        <section className="panel">
          <div className="section-heading">
            <h2>Quick log</h2>
            <span>{selectedFoodId ? "selected" : "choose food"}</span>
          </div>
          <QuickAddForm
            foods={foods}
            selectedFoodId={selectedFoodId}
            token={token}
            onLogged={onLogged}
            onError={onError}
          />
        </section>
      ) : null}

      {mode === "manual" ? (
        <section className="panel">
          <div className="section-heading">
            <h2>Manual food entry</h2>
            <span>save locally</span>
          </div>
          <ManualFoodForm
            initialBarcode={manualBarcode}
            token={token}
            onLogged={onLogged}
            onError={onError}
          />
        </section>
      ) : null}
    </section>
  );
}
