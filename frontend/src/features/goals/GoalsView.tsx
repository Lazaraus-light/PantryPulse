import { Target } from "lucide-react";
import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import { NumberField, StatusPill } from "../../components/ui";
import { api } from "../../services/api";
import type { Goal, User } from "../../types";
import {
  activityLevelOptions,
  defaultPaceForGoalType,
  estimateGoalTargets,
  goalPaceOptions
} from "../../utils/goalEstimates";
import {
  gramsFromMacroPercents,
  macroPercentTotal,
  macroPercentsFromGoal,
  type MacroPercentTargets
} from "../../utils/macros";
import { round } from "../../utils/format";

type GoalDraft = {
  target_calories: number;
  macroPercents: MacroPercentTargets;
  fiber_g: number;
  step_goal: number;
  goal_type: string;
  activity_level: string;
  goal_pace_kg_per_week: number;
};

export function GoalsView({
  goal,
  token,
  user,
  onSaved,
  onError
}: {
  goal: Goal;
  token: string;
  user: User;
  onSaved: (goal: Goal) => void;
  onError: (error: unknown) => void;
}) {
  const [draft, setDraft] = useState<GoalDraft>(() => draftFromGoal(goal));

  useEffect(() => setDraft(draftFromGoal(goal)), [goal]);

  const macroTotal = macroPercentTotal(draft.macroPercents);
  const derivedGrams = gramsFromMacroPercents(draft.target_calories, draft.macroPercents);
  const estimate = estimateGoalTargets({
    activityLevel: draft.activity_level,
    goalPaceKgPerWeek: draft.goal_pace_kg_per_week,
    goalType: draft.goal_type,
    user
  });

  async function submit(event: FormEvent) {
    event.preventDefault();
    try {
      const nextGoal = await api.updateGoal(token, {
        target_calories: Number(draft.target_calories),
        protein_g: derivedGrams.protein_g,
        carbs_g: derivedGrams.carbs_g,
        fat_g: derivedGrams.fat_g,
        fiber_g: Number(draft.fiber_g),
        step_goal: Number(draft.step_goal),
        goal_type: draft.goal_type,
        activity_level: draft.activity_level,
        goal_pace_kg_per_week: draft.goal_pace_kg_per_week
      });
      onSaved(nextGoal);
    } catch (error) {
      onError(error);
    }
  }

  return (
    <section className="panel">
      <div className="section-heading">
        <h2>Targets</h2>
        <StatusPill
          label={`${round(macroTotal)}% allocated`}
          tone={macroTotal > 100 ? "warn" : "accent"}
          icon={<Target size={14} />}
        />
      </div>
      <form className="form-grid" onSubmit={submit}>
        <label>
          Goal type
          <select value={draft.goal_type} onChange={(event) => {
            const goalType = event.target.value;
            setDraft({
              ...draft,
              goal_type: goalType,
              goal_pace_kg_per_week: defaultPaceForGoalType(goalType)
            });
          }}>
            <option value="maintenance">Maintenance</option>
            <option value="weight_loss">Weight loss</option>
            <option value="weight_gain">Weight gain</option>
            <option value="muscle_gain">Muscle gain</option>
          </select>
        </label>
        <div className="number-grid">
          <label>
            Activity level
            <select value={draft.activity_level} onChange={(event) => setDraft({ ...draft, activity_level: event.target.value })}>
              {activityLevelOptions.map((option) => (
                <option key={option.value} value={option.value}>{option.label}</option>
              ))}
            </select>
          </label>
          <label>
            Goal pace
            <select value={draft.goal_pace_kg_per_week} onChange={(event) => setDraft({ ...draft, goal_pace_kg_per_week: Number(event.target.value) })}>
              {goalPaceOptions(draft.goal_type).map((option) => (
                <option key={option.value} value={option.value}>{option.label}</option>
              ))}
            </select>
          </label>
        </div>
        <div className="goal-estimate">
          {estimate ? (
            <>
              <div className="goal-estimate-summary">
                <span>BMR {round(estimate.bmrCalories)} kcal/day</span>
                <span>Maintenance {round(estimate.maintenanceCalories)} kcal/day</span>
                <strong>Suggested {round(estimate.targetCalories)} kcal/day</strong>
                {estimate.bmi ? <span>BMI {round(estimate.bmi)} ({estimate.bmiCategory})</span> : null}
                <span>{estimate.basis}</span>
              </div>
              <button
                className="secondary-button settings-action"
                onClick={() => setDraft({
                  ...draft,
                  target_calories: estimate.targetCalories,
                  macroPercents: estimate.macroPercents
                })}
                type="button"
              >
                Apply suggestion
              </button>
            </>
          ) : (
            <p className="empty-state">Set weight, height, birth year, and sex in Profile for BMR-based goals. Body fat can be used as a fallback estimate.</p>
          )}
        </div>
        <div className="number-grid">
          <NumberField label="Calories" value={draft.target_calories} onChange={(value) => setDraft({ ...draft, target_calories: value })} />
          <NumberField
            label="Protein %"
            max={100}
            step={1}
            value={draft.macroPercents.protein}
            onChange={(value) => setDraft({ ...draft, macroPercents: { ...draft.macroPercents, protein: value } })}
          />
          <NumberField
            label="Carbs %"
            max={100}
            step={1}
            value={draft.macroPercents.carbs}
            onChange={(value) => setDraft({ ...draft, macroPercents: { ...draft.macroPercents, carbs: value } })}
          />
          <NumberField
            label="Fat %"
            max={100}
            step={1}
            value={draft.macroPercents.fat}
            onChange={(value) => setDraft({ ...draft, macroPercents: { ...draft.macroPercents, fat: value } })}
          />
          <NumberField label="Fiber" value={draft.fiber_g} onChange={(value) => setDraft({ ...draft, fiber_g: value })} />
          <NumberField label="Steps" value={draft.step_goal} onChange={(value) => setDraft({ ...draft, step_goal: value })} />
        </div>
        <div className="macro-percent-preview">
          <span>Protein {round(draft.macroPercents.protein)}%</span>
          <span>Carbs {round(draft.macroPercents.carbs)}%</span>
          <span>Fat {round(draft.macroPercents.fat)}%</span>
        </div>
        <button className="primary-button" type="submit">
          <Target size={18} />
          Save targets
        </button>
      </form>
    </section>
  );
}

function draftFromGoal(goal: Goal): GoalDraft {
  return {
    target_calories: goal.target_calories,
    macroPercents: macroPercentsFromGoal(goal),
    fiber_g: goal.fiber_g,
    step_goal: goal.step_goal,
    goal_type: goal.goal_type,
    activity_level: goal.activity_level ?? "moderate",
    goal_pace_kg_per_week: goal.goal_pace_kg_per_week ?? defaultPaceForGoalType(goal.goal_type)
  };
}
