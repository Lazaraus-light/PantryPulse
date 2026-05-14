import { Heart } from "lucide-react";
import type { Food } from "../../types";
import { RecentFoods } from "./RecentFoods";

export function FavoriteFoods({
  foods,
  onPick,
  onToggleFavorite
}: {
  foods: Food[];
  onPick: (foodId: string) => void;
  onToggleFavorite: (food: Food) => void;
}) {
  const favorites = foods.filter((food) => food.is_favorite);

  return (
    <div className="view-stack compact-stack">
      <div className="section-heading flush-heading">
        <h2>Favorite foods</h2>
        <Heart size={20} />
      </div>
      {favorites.length === 0 ? (
        <p className="empty-state">Favorite foods will appear here after you pin them from search or recent foods.</p>
      ) : (
        <RecentFoods foods={favorites} onPick={onPick} onToggleFavorite={onToggleFavorite} />
      )}
    </div>
  );
}
