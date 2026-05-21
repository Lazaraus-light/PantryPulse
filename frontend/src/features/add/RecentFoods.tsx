import { Heart, Plus } from "lucide-react";
import type { Food } from "../../types";
import { round } from "../../utils/format";

export function RecentFoods({
  foods,
  limit = 8,
  emptyLabel = "No saved foods yet.",
  onPick,
  onToggleFavorite
}: {
  foods: Food[];
  limit?: number;
  emptyLabel?: string;
  onPick: (foodId: string) => void;
  onToggleFavorite?: (food: Food) => void;
}) {
  if (foods.length === 0) {
    return <p className="empty-state">{emptyLabel}</p>;
  }

  return (
    <div className="meal-list">
      {foods.slice(0, limit).map((food) => (
        <article className="meal-row" key={food.id}>
          <div>
            <strong>{food.name}</strong>
            <span>{food.brand || food.serving_size_unit} · {round(food.calories_per_serving)} kcal</span>
          </div>
          <div className="meal-macros">
            <strong>{round(food.protein_g)}p / {round(food.carbs_g)}c / {round(food.fat_g)}f</strong>
            <span>{food.is_favorite ? "favorite" : food.visibility}</span>
          </div>
          {onToggleFavorite ? (
            <button
              aria-label={food.is_favorite ? `Remove ${food.name} from favorites` : `Add ${food.name} to favorites`}
              className={food.is_favorite ? "favorite-button active" : "favorite-button"}
              onClick={() => onToggleFavorite(food)}
              type="button"
            >
              <Heart size={16} />
            </button>
          ) : null}
          <button className="text-button inline" onClick={() => onPick(food.id)} type="button">
            <Plus size={14} />
            Use
          </button>
        </article>
      ))}
    </div>
  );
}
