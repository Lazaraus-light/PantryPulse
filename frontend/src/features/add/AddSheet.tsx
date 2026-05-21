import { Search } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { api } from "../../services/api";
import type { AiStatus, Food, FoodEntryDraft, Household } from "../../types";
import { AddActions, type AddMode } from "./AddActions";
import { BarcodeScanner } from "./BarcodeScanner";
import { ManualFoodForm } from "./ManualFoodForm";
import { NutritionScanner } from "./NutritionScanner";
import { QuickAddForm } from "./QuickAddForm";
import { RecentFoods } from "./RecentFoods";

export function AddSheet({
  aiStatus,
  defaultLogDate,
  drafts,
  foods,
  households,
  token,
  onLogged,
  onChanged,
  onError
}: {
  aiStatus: AiStatus | null;
  defaultLogDate: string;
  drafts: FoodEntryDraft[];
  foods: Food[];
  households: Household[];
  token: string;
  onLogged: (loggedDate?: string) => Promise<void>;
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [mode, setMode] = useState<AddMode>("food");
  const [query, setQuery] = useState("");
  const [remoteFoods, setRemoteFoods] = useState<Food[]>([]);
  const [searching, setSearching] = useState(false);
  const [selectedFoodId, setSelectedFoodId] = useState("");
  const [manualBarcode, setManualBarcode] = useState("");

  useEffect(() => {
    const term = query.trim();
    if (!term) {
      setRemoteFoods([]);
      setSearching(false);
      return;
    }

    let active = true;
    setSearching(true);
    const timeout = window.setTimeout(() => {
      api
        .listFoods(token, term, 20)
        .then((results) => {
          if (active) {
            setRemoteFoods(results);
          }
        })
        .catch((error) => {
          if (active) {
            onError(error);
          }
        })
        .finally(() => {
          if (active) {
            setSearching(false);
          }
        });
    }, 250);

    return () => {
      active = false;
      window.clearTimeout(timeout);
    };
  }, [onError, query, token]);

  const filteredFoods = useMemo(() => {
    const term = query.trim().toLowerCase();
    if (!term) {
      return foods;
    }
    const sourceFoods = remoteFoods.length ? remoteFoods : foods;
    return sourceFoods.filter((food) =>
      [food.name, food.brand, food.barcode]
        .filter(Boolean)
        .some((value) => value!.toLowerCase().includes(term))
    );
  }, [foods, query, remoteFoods]);
  const favoriteFoods = useMemo(() => foods.filter((food) => food.is_favorite), [foods]);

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

      {mode === "food" ? (
        <section className="panel">
          <div className="section-heading">
            <h2>Food</h2>
            <span>{searching ? "searching" : <Search size={20} />}</span>
          </div>
          <label>
            Search
            <input value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Food, brand, barcode" />
          </label>
          <div className="stacked-list">
            {query.trim() ? (
              <RecentFoods
                foods={filteredFoods}
                limit={20}
                emptyLabel="No matching foods."
                onPick={pickFood}
                onToggleFavorite={toggleFavorite}
              />
            ) : (
              <>
                {favoriteFoods.length ? (
                  <div className="compact-stack">
                    <div className="section-heading flush-heading">
                      <h2>Favorites</h2>
                      <span>{favoriteFoods.length}</span>
                    </div>
                    <RecentFoods
                      foods={favoriteFoods}
                      limit={6}
                      onPick={pickFood}
                      onToggleFavorite={toggleFavorite}
                    />
                  </div>
                ) : null}
                <div className="compact-stack">
                  <div className="section-heading flush-heading">
                    <h2>Recent foods</h2>
                    <span>{foods.length}</span>
                  </div>
                  <RecentFoods
                    foods={foods}
                    limit={12}
                    emptyLabel="No saved foods yet."
                    onPick={pickFood}
                    onToggleFavorite={toggleFavorite}
                  />
                </div>
              </>
            )}
          </div>
        </section>
      ) : null}

      {mode === "barcode" ? (
        <BarcodeScanner
          defaultLogDate={defaultLogDate}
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
            defaultLogDate={defaultLogDate}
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
            defaultLogDate={defaultLogDate}
            initialBarcode={manualBarcode}
            token={token}
            onLogged={onLogged}
            onChanged={onChanged}
            onError={onError}
          />
        </section>
      ) : null}
    </section>
  );
}
