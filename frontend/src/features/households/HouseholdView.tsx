import { BookOpen, Home, Plus, Trophy, Users } from "lucide-react";
import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import { MetricCard, NumberField } from "../../components/ui";
import { api } from "../../services/api";
import type {
  Household,
  HouseholdAnalytics,
  HouseholdChallenge,
  HouseholdRecipe,
  HouseholdSharedMeal
} from "../../types";
import { formatTime, percent, round, splitLines, todayIso } from "../../utils/format";

function emptySharedMealDraft() {
  return {
    name: "",
    meal_type: "dinner",
    servings: 1,
    calories_per_serving: 0,
    protein_g: 0,
    carbs_g: 0,
    fat_g: 0,
    fiber_g: 0,
    notes: ""
  };
}

function emptyHouseholdRecipeDraft() {
  return {
    name: "",
    description: "",
    servings: 4,
    calories_per_serving: 0,
    protein_g: 0,
    carbs_g: 0,
    fat_g: 0,
    fiber_g: 0
  };
}

function emptyChallengeDraft() {
  return {
    name: "",
    description: "",
    metric: "steps",
    target_value: 0,
    start_date: todayIso(),
    end_date: todayIso()
  };
}

export function HouseholdView({
  token,
  households,
  onChanged,
  onError
}: {
  token: string;
  households: Household[];
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [selectedHouseholdId, setSelectedHouseholdId] = useState("");
  const [date, setDate] = useState(todayIso());
  const [analytics, setAnalytics] = useState<HouseholdAnalytics | null>(null);
  const [sharedMeals, setSharedMeals] = useState<HouseholdSharedMeal[]>([]);
  const [recipes, setRecipes] = useState<HouseholdRecipe[]>([]);
  const [challenges, setChallenges] = useState<HouseholdChallenge[]>([]);
  const [householdName, setHouseholdName] = useState("");
  const [mealDraft, setMealDraft] = useState(emptySharedMealDraft);
  const [recipeDraft, setRecipeDraft] = useState(emptyHouseholdRecipeDraft);
  const [ingredientsText, setIngredientsText] = useState("");
  const [instructionsText, setInstructionsText] = useState("");
  const [challengeDraft, setChallengeDraft] = useState(emptyChallengeDraft);
  const [checkinChallengeId, setCheckinChallengeId] = useState("");
  const [checkinValue, setCheckinValue] = useState(0);
  const [checkinNote, setCheckinNote] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!selectedHouseholdId && households.length > 0) {
      setSelectedHouseholdId(households[0].id);
    }
  }, [households, selectedHouseholdId]);

  useEffect(() => {
    if (!selectedHouseholdId) {
      setAnalytics(null);
      setSharedMeals([]);
      setRecipes([]);
      setChallenges([]);
      return;
    }
    void loadHouseholdData(selectedHouseholdId, date);
  }, [selectedHouseholdId, date]);

  useEffect(() => {
    if (challenges.length === 0) {
      setCheckinChallengeId("");
      return;
    }
    if (!challenges.some((challenge) => challenge.id === checkinChallengeId)) {
      setCheckinChallengeId(challenges[0].id);
    }
  }, [challenges, checkinChallengeId]);

  async function loadHouseholdData(householdId = selectedHouseholdId, targetDate = date) {
    if (!householdId) {
      return;
    }
    setBusy(true);
    try {
      const [nextAnalytics, nextMeals, nextRecipes, nextChallenges] = await Promise.all([
        api.householdAnalytics(token, householdId, targetDate),
        api.householdSharedMeals(token, householdId, targetDate),
        api.householdRecipes(token, householdId),
        api.householdChallenges(token, householdId)
      ]);
      setAnalytics(nextAnalytics);
      setSharedMeals(nextMeals);
      setRecipes(nextRecipes);
      setChallenges(nextChallenges);
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function createHousehold(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    try {
      const household = await api.createHousehold(token, { name: householdName });
      setSelectedHouseholdId(household.id);
      setHouseholdName("");
      await onChanged("Household created.");
      await loadHouseholdData(household.id, date);
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function createSharedMeal(event: FormEvent) {
    event.preventDefault();
    if (!selectedHouseholdId) {
      return;
    }
    setBusy(true);
    try {
      await api.createHouseholdSharedMeal(token, selectedHouseholdId, {
        ...mealDraft,
        served_at: `${date}T18:00:00.000Z`
      });
      setMealDraft(emptySharedMealDraft());
      await loadHouseholdData();
      await onChanged("Shared meal added.");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function createRecipe(event: FormEvent) {
    event.preventDefault();
    if (!selectedHouseholdId) {
      return;
    }
    setBusy(true);
    try {
      await api.createHouseholdRecipe(token, selectedHouseholdId, {
        ...recipeDraft,
        ingredients: splitLines(ingredientsText),
        instructions: splitLines(instructionsText)
      });
      setRecipeDraft(emptyHouseholdRecipeDraft());
      setIngredientsText("");
      setInstructionsText("");
      await loadHouseholdData();
      await onChanged("Recipe saved.");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function createChallenge(event: FormEvent) {
    event.preventDefault();
    if (!selectedHouseholdId) {
      return;
    }
    setBusy(true);
    try {
      await api.createHouseholdChallenge(token, selectedHouseholdId, challengeDraft);
      setChallengeDraft(emptyChallengeDraft());
      await loadHouseholdData();
      await onChanged("Challenge created.");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function createCheckin(event: FormEvent) {
    event.preventDefault();
    if (!selectedHouseholdId || !checkinChallengeId) {
      return;
    }
    setBusy(true);
    try {
      await api.createHouseholdChallengeCheckin(token, selectedHouseholdId, checkinChallengeId, {
        checkin_date: date,
        value: Number(checkinValue),
        note: checkinNote || null
      });
      setCheckinNote("");
      await loadHouseholdData();
      await onChanged("Challenge check-in saved.");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  const selectedHousehold = households.find((household) => household.id === selectedHouseholdId);

  return (
    <section className="view-stack">
      <section className="panel">
        <div className="section-heading">
          <h2>Household</h2>
          <Users size={20} />
        </div>
        <div className="number-grid">
          <label>
            Space
            <select value={selectedHouseholdId} onChange={(event) => setSelectedHouseholdId(event.target.value)}>
              <option value="">Select</option>
              {households.map((household) => (
                <option key={household.id} value={household.id}>
                  {household.name}
                </option>
              ))}
            </select>
          </label>
          <label>
            Date
            <input value={date} onChange={(event) => setDate(event.target.value)} type="date" />
          </label>
        </div>
        <form className="form-grid household-create" onSubmit={createHousehold}>
          <label>
            New household
            <input value={householdName} onChange={(event) => setHouseholdName(event.target.value)} />
          </label>
          <button className="primary-button" disabled={busy || !householdName.trim()} type="submit">
            <Home size={18} />
            Create
          </button>
        </form>
      </section>

      {selectedHousehold ? (
        <>
          <div className="macro-grid">
            <MetricCard label="Members" value={analytics?.member_count ?? 0} unit="people" />
            <MetricCard label="Meals" value={analytics?.shared_meal_count ?? 0} unit="shared" />
            <MetricCard label="Recipes" value={analytics?.recipe_count ?? 0} unit="saved" />
            <MetricCard label="Challenges" value={analytics?.active_challenge_count ?? 0} unit="active" />
          </div>

          <section className="panel">
            <div className="section-heading">
              <h2>Shared meals</h2>
              <span>{selectedHousehold.name}</span>
            </div>
            <form className="form-grid" onSubmit={createSharedMeal}>
              <label>
                Name
                <input value={mealDraft.name} onChange={(event) => setMealDraft({ ...mealDraft, name: event.target.value })} required />
              </label>
              <div className="number-grid">
                <label>
                  Meal
                  <select value={mealDraft.meal_type} onChange={(event) => setMealDraft({ ...mealDraft, meal_type: event.target.value })}>
                    <option value="breakfast">Breakfast</option>
                    <option value="lunch">Lunch</option>
                    <option value="dinner">Dinner</option>
                    <option value="snack">Snack</option>
                  </select>
                </label>
                <NumberField label="Servings" value={mealDraft.servings} onChange={(value) => setMealDraft({ ...mealDraft, servings: value })} />
                <NumberField label="Calories" value={mealDraft.calories_per_serving} onChange={(value) => setMealDraft({ ...mealDraft, calories_per_serving: value })} />
                <NumberField label="Protein" value={mealDraft.protein_g} onChange={(value) => setMealDraft({ ...mealDraft, protein_g: value })} />
                <NumberField label="Carbs" value={mealDraft.carbs_g} onChange={(value) => setMealDraft({ ...mealDraft, carbs_g: value })} />
                <NumberField label="Fat" value={mealDraft.fat_g} onChange={(value) => setMealDraft({ ...mealDraft, fat_g: value })} />
              </div>
              <label>
                Notes
                <input value={mealDraft.notes} onChange={(event) => setMealDraft({ ...mealDraft, notes: event.target.value })} />
              </label>
              <button className="primary-button" disabled={busy || !mealDraft.name.trim()} type="submit">
                <Plus size={18} />
                Add shared meal
              </button>
            </form>
            <div className="meal-list stacked-list">
              {sharedMeals.length === 0 ? (
                <p className="empty-state">No shared meals for this date.</p>
              ) : (
                sharedMeals.map((meal) => (
                  <article className="meal-row" key={meal.id}>
                    <div>
                      <strong>{meal.name}</strong>
                      <span>{meal.meal_type} · {formatTime(meal.served_at)}</span>
                    </div>
                    <div className="meal-macros">
                      <strong>{round(meal.total_calories)} kcal</strong>
                      <span>{round(meal.total_protein_g)}p / {round(meal.total_carbs_g)}c / {round(meal.total_fat_g)}f</span>
                    </div>
                  </article>
                ))
              )}
            </div>
          </section>

          <section className="panel">
            <div className="section-heading">
              <h2>Recipes</h2>
              <BookOpen size={20} />
            </div>
            <form className="form-grid" onSubmit={createRecipe}>
              <label>
                Name
                <input value={recipeDraft.name} onChange={(event) => setRecipeDraft({ ...recipeDraft, name: event.target.value })} required />
              </label>
              <div className="number-grid">
                <NumberField label="Servings" value={recipeDraft.servings} onChange={(value) => setRecipeDraft({ ...recipeDraft, servings: value })} />
                <NumberField label="Calories" value={recipeDraft.calories_per_serving} onChange={(value) => setRecipeDraft({ ...recipeDraft, calories_per_serving: value })} />
                <NumberField label="Protein" value={recipeDraft.protein_g} onChange={(value) => setRecipeDraft({ ...recipeDraft, protein_g: value })} />
                <NumberField label="Carbs" value={recipeDraft.carbs_g} onChange={(value) => setRecipeDraft({ ...recipeDraft, carbs_g: value })} />
              </div>
              <label>
                Ingredients
                <textarea value={ingredientsText} onChange={(event) => setIngredientsText(event.target.value)} rows={4} required />
              </label>
              <label>
                Steps
                <textarea value={instructionsText} onChange={(event) => setInstructionsText(event.target.value)} rows={4} />
              </label>
              <button className="primary-button" disabled={busy || !recipeDraft.name.trim() || !ingredientsText.trim()} type="submit">
                <BookOpen size={18} />
                Save recipe
              </button>
            </form>
            <div className="draft-list stacked-list">
              {recipes.length === 0 ? (
                <p className="empty-state">No shared recipes yet.</p>
              ) : (
                recipes.map((recipe) => (
                  <article className="draft-chip read-only" key={recipe.id}>
                    <strong>{recipe.name}</strong>
                    <span>{round(recipe.calories_per_serving)} kcal · {recipe.ingredients.length} ingredients</span>
                  </article>
                ))
              )}
            </div>
          </section>

          <section className="panel">
            <div className="section-heading">
              <h2>Challenges</h2>
              <Trophy size={20} />
            </div>
            <form className="form-grid" onSubmit={createChallenge}>
              <label>
                Name
                <input value={challengeDraft.name} onChange={(event) => setChallengeDraft({ ...challengeDraft, name: event.target.value })} required />
              </label>
              <div className="number-grid">
                <label>
                  Metric
                  <select value={challengeDraft.metric} onChange={(event) => setChallengeDraft({ ...challengeDraft, metric: event.target.value })}>
                    <option value="steps">Steps</option>
                    <option value="workout_minutes">Workout minutes</option>
                    <option value="shared_meals">Shared meals</option>
                    <option value="custom">Custom</option>
                  </select>
                </label>
                <NumberField label="Target" value={challengeDraft.target_value} onChange={(value) => setChallengeDraft({ ...challengeDraft, target_value: value })} />
                <label>
                  Starts
                  <input value={challengeDraft.start_date} onChange={(event) => setChallengeDraft({ ...challengeDraft, start_date: event.target.value })} type="date" />
                </label>
                <label>
                  Ends
                  <input value={challengeDraft.end_date} onChange={(event) => setChallengeDraft({ ...challengeDraft, end_date: event.target.value })} type="date" />
                </label>
              </div>
              <button className="primary-button" disabled={busy || !challengeDraft.name.trim()} type="submit">
                <Trophy size={18} />
                Create challenge
              </button>
            </form>

            <form className="form-grid household-create" onSubmit={createCheckin}>
              <label>
                Check-in
                <select value={checkinChallengeId} onChange={(event) => setCheckinChallengeId(event.target.value)}>
                  <option value="">Select</option>
                  {challenges.map((challenge) => (
                    <option key={challenge.id} value={challenge.id}>
                      {challenge.name}
                    </option>
                  ))}
                </select>
              </label>
              <NumberField label="Value" value={checkinValue} onChange={setCheckinValue} />
              <label>
                Note
                <input value={checkinNote} onChange={(event) => setCheckinNote(event.target.value)} />
              </label>
              <button className="primary-button" disabled={busy || !checkinChallengeId} type="submit">
                <Plus size={18} />
                Check in
              </button>
            </form>

            <div className="draft-list stacked-list">
              {challenges.length === 0 ? (
                <p className="empty-state">No active challenges yet.</p>
              ) : (
                challenges.map((challenge) => (
                  <article className="draft-chip read-only" key={challenge.id}>
                    <strong>{challenge.name}</strong>
                    <span>{round(challenge.total_value)} / {round(challenge.target_value)} {challenge.metric.replace(/_/g, " ")}</span>
                    <div className="mini-progress">
                      <span style={{ width: `${Math.min(percent(challenge.total_value, challenge.target_value), 100)}%` }} />
                    </div>
                  </article>
                ))
              )}
            </div>
          </section>
        </>
      ) : (
        <section className="panel">
          <p className="empty-state">No household selected.</p>
        </section>
      )}
    </section>
  );
}
