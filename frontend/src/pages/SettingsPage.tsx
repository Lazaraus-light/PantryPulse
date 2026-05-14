import { Settings, Target, Users } from "lucide-react";
import { useState } from "react";
import { AdminView } from "../features/admin/AdminView";
import { GoalsView } from "../features/goals/GoalsView";
import { HouseholdView } from "../features/households/HouseholdView";
import type { AdminSettings, FederationStatus, Goal, Household, User } from "../types";

type SettingsTab = "goals" | "household" | "admin";

export function SettingsPage({
  adminSettings,
  federation,
  goal,
  households,
  token,
  user,
  onChanged,
  onError,
  onGoalSaved
}: {
  adminSettings: AdminSettings | null;
  federation: FederationStatus | null;
  goal: Goal;
  households: Household[];
  token: string;
  user: User;
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
  onGoalSaved: (goal: Goal) => void;
}) {
  const [tab, setTab] = useState<SettingsTab>("goals");

  return (
    <section className="view-stack">
      <section className="panel">
        <div className="section-heading">
          <h2>Settings</h2>
          <Settings size={20} />
        </div>
        <div className="segmented settings-tabs">
          <button className={tab === "goals" ? "active" : ""} onClick={() => setTab("goals")} type="button">
            <Target size={16} />
            Goals
          </button>
          <button className={tab === "household" ? "active" : ""} onClick={() => setTab("household")} type="button">
            <Users size={16} />
            Household
          </button>
          <button className={tab === "admin" ? "active" : ""} onClick={() => setTab("admin")} type="button">
            <Settings size={16} />
            Admin
          </button>
        </div>
      </section>

      {tab === "goals" ? (
        <GoalsView
          goal={goal}
          token={token}
          onSaved={onGoalSaved}
          onError={onError}
        />
      ) : null}

      {tab === "household" ? (
        <HouseholdView
          token={token}
          households={households}
          onChanged={onChanged}
          onError={onError}
        />
      ) : null}

      {tab === "admin" ? (
        <AdminView
          user={user}
          adminSettings={adminSettings}
          federation={federation}
        />
      ) : null}
    </section>
  );
}
