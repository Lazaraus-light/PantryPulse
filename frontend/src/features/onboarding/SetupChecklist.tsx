import { CheckCircle2, Circle, ChevronDown, ChevronRight } from "lucide-react";
import { useMemo, useState } from "react";
import { StatusPill } from "../../components/ui";
import type { SettingsTab } from "../../routes/routes";
import type { DailyHealthResponse, DailyMealsResponse, Food, Goal, HealthProvider, Household, User } from "../../types";

export type SetupTarget =
  | { screen: "add" }
  | { screen: "health" }
  | { screen: "settings"; tab: SettingsTab };

export type SetupChecklistItem = {
  id: string;
  title: string;
  description: string;
  actionLabel: string;
  completed: boolean;
  optional?: boolean;
  target: SetupTarget;
};

type SetupChecklistProps = {
  daily: DailyMealsResponse;
  foods: Food[];
  goal: Goal;
  healthDaily: DailyHealthResponse;
  healthProviders: HealthProvider[];
  households: Household[];
  user: User;
  onNavigate: (target: SetupTarget) => void;
};

export function SetupChecklist({
  daily,
  foods,
  goal,
  healthDaily,
  healthProviders,
  households,
  user,
  onNavigate
}: SetupChecklistProps) {
  const storageKey = `pantrypulse.setupChecklist.${user.id}`;
  const [collapsed, setCollapsed] = useState(() => readCollapsed(storageKey));
  const items = useMemo(
    () => buildSetupChecklistItems({ daily, foods, goal, healthDaily, healthProviders, households, user }),
    [daily, foods, goal, healthDaily, healthProviders, households, user]
  );
  const requiredItems = items.filter((item) => !item.optional);
  const completedRequired = requiredItems.filter((item) => item.completed).length;
  const setupComplete = completedRequired === requiredItems.length;

  if (setupComplete && collapsed) {
    return null;
  }

  function toggleCollapsed() {
    const next = !collapsed;
    setCollapsed(next);
    writeCollapsed(storageKey, next);
  }

  return (
    <section className="panel setup-panel">
      <div className="section-heading">
        <div>
          <h2>Setup checklist</h2>
          <span>{completedRequired} of {requiredItems.length} essentials complete</span>
        </div>
        <button className="text-button inline" onClick={toggleCollapsed} type="button">
          {collapsed ? <ChevronRight size={16} /> : <ChevronDown size={16} />}
          {collapsed ? "Resume setup" : setupComplete ? "Hide setup" : "Collapse"}
        </button>
      </div>
      <div className="setup-progress" aria-label="Setup progress">
        <span style={{ width: `${Math.round((completedRequired / requiredItems.length) * 100)}%` }} />
      </div>

      {collapsed ? (
        <p className="empty-state">Resume setup when you want help with goals, pantry, devices, and household options.</p>
      ) : (
        <div className="setup-list">
          {items.map((item) => (
            <article className={`setup-item ${item.completed ? "done" : ""}`} key={item.id}>
              <div className="setup-icon" aria-hidden="true">
                {item.completed ? <CheckCircle2 size={20} /> : <Circle size={20} />}
              </div>
              <div className="setup-copy">
                <div>
                  <strong>{item.title}</strong>
                  {item.optional ? <StatusPill label="optional" tone="neutral" /> : null}
                </div>
                <span>{item.description}</span>
              </div>
              <button className="secondary-button compact-button" onClick={() => onNavigate(item.target)} type="button">
                {item.completed ? "Review" : item.actionLabel}
              </button>
            </article>
          ))}
        </div>
      )}
    </section>
  );
}

export function buildSetupChecklistItems({
  daily,
  foods,
  goal,
  healthDaily,
  healthProviders,
  households,
  user
}: {
  daily: DailyMealsResponse;
  foods: Food[];
  goal: Goal;
  healthDaily: DailyHealthResponse;
  healthProviders: HealthProvider[];
  households: Household[];
  user: User;
}): SetupChecklistItem[] {
  const profileComplete = Boolean(user.weight_kg && user.height_cm && user.birth_year && user.sex_for_bmr);
  const goalComplete = Boolean(goal.id && goal.target_calories > 0 && !matchesDefaultGoal(goal));
  const firstFoodComplete = foods.length > 0 || daily.meals.length > 0;
  const healthComplete = healthDaily.samples.length > 0 || healthProviders.some(providerIsConnected);
  const householdComplete = households.length > 0;

  return [
    {
      id: "profile",
      title: "Add profile basics",
      description: "Weight, height, birth year, and BMR sex unlock BMI, BMR, and better goal suggestions.",
      actionLabel: "Open profile",
      completed: profileComplete,
      target: { screen: "settings", tab: "profile" }
    },
    {
      id: "goals",
      title: "Set nutrition goal",
      description: "Choose calories, macro percentages, activity level, and weekly pace.",
      actionLabel: "Set goals",
      completed: goalComplete,
      target: { screen: "settings", tab: "goals" }
    },
    {
      id: "first-food",
      title: "Log first food",
      description: "Search, scan a barcode, use OCR, or create a manual food entry.",
      actionLabel: "Add food",
      completed: firstFoodComplete,
      target: { screen: "add" }
    },
    {
      id: "pantry",
      title: "Start pantry",
      description: "Add a few staples so recipes can highlight what is ready to cook.",
      actionLabel: "Open pantry",
      completed: false,
      optional: true,
      target: { screen: "settings", tab: "pantry" }
    },
    {
      id: "health",
      title: "Connect or log health",
      description: "Use manual entries or connect a bridge for steps, workouts, weight, and body fat.",
      actionLabel: "Open health",
      completed: healthComplete,
      optional: true,
      target: { screen: "health" }
    },
    {
      id: "household",
      title: "Create household",
      description: "Invite people later if you want shared pantry, shopping, recipes, or challenges.",
      actionLabel: "Open household",
      completed: householdComplete,
      optional: true,
      target: { screen: "settings", tab: "household" }
    }
  ];
}

function providerIsConnected(provider: HealthProvider) {
  return provider.status === "connected" || Boolean(provider.last_synced_at);
}

function matchesDefaultGoal(goal: Goal) {
  return goal.target_calories === 2200
    && goal.protein_g === 150
    && goal.carbs_g === 220
    && goal.fat_g === 70
    && goal.fiber_g === 30
    && goal.step_goal === 8000
    && goal.goal_type === "maintenance"
    && (goal.activity_level ?? "moderate") === "moderate"
    && (goal.goal_pace_kg_per_week ?? 0) === 0;
}

function readCollapsed(storageKey: string) {
  if (typeof window === "undefined") {
    return false;
  }
  try {
    return window.localStorage.getItem(storageKey) === "collapsed";
  } catch {
    return false;
  }
}

function writeCollapsed(storageKey: string, collapsed: boolean) {
  if (typeof window === "undefined") {
    return;
  }
  try {
    if (collapsed) {
      window.localStorage.setItem(storageKey, "collapsed");
    } else {
      window.localStorage.removeItem(storageKey);
    }
  } catch {
    // Setup progress is derived from account data; local storage is only a display preference.
  }
}
