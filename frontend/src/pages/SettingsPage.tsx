import { BookOpen, Database, LogOut, Package, Palette, Settings, Shield, ShoppingCart, Target, UserCircle, Users } from "lucide-react";
import { useState } from "react";
import { ThemeSelector } from "../components/ThemeSelector";
import { AdminView } from "../features/admin/AdminView";
import { GoalsView } from "../features/goals/GoalsView";
import { HouseholdView } from "../features/households/HouseholdView";
import { PantryView } from "../features/pantry/PantryView";
import { RecipesView } from "../features/recipes/RecipesView";
import { ShoppingListsView } from "../features/shopping/ShoppingListsView";
import { StatusView } from "../features/status/StatusView";
import type { AdminProviderStatus, AdminSettings, AiStatus, ExternalRecipeProvider, FederationStatus, Food, Goal, HealthProvider, Household, User } from "../types";

type SettingsTab = "profile" | "goals" | "household" | "pantry" | "shopping" | "recipes" | "theme" | "status" | "admin" | "data";

export function SettingsPage({
  adminSettings,
  adminProviderStatus,
  federation,
  foods,
  goal,
  households,
  aiStatus,
  externalRecipeProviders,
  healthProviders,
  serverStatus,
  token,
  user,
  onChanged,
  onError,
  onGoalSaved,
  onRefresh,
  onSignOut
}: {
  adminSettings: AdminSettings | null;
  adminProviderStatus: AdminProviderStatus[];
  aiStatus: AiStatus | null;
  externalRecipeProviders: ExternalRecipeProvider[];
  federation: FederationStatus | null;
  foods: Food[];
  goal: Goal;
  healthProviders: HealthProvider[];
  households: Household[];
  serverStatus: "checking" | "online" | "offline";
  token: string;
  user: User;
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
  onGoalSaved: (goal: Goal) => void;
  onRefresh: () => Promise<void>;
  onSignOut: () => void;
}) {
  const [tab, setTab] = useState<SettingsTab>("profile");
  const isAdmin = user.is_admin;

  return (
    <section className="view-stack">
      <section className="panel">
        <div className="section-heading">
          <h2>Settings</h2>
          <Settings size={20} />
        </div>
        <div className="segmented settings-tabs">
          <button className={tab === "profile" ? "active" : ""} onClick={() => setTab("profile")} type="button">
            <UserCircle size={16} />
            Profile
          </button>
          <button className={tab === "goals" ? "active" : ""} onClick={() => setTab("goals")} type="button">
            <Target size={16} />
            Goals
          </button>
          <button className={tab === "household" ? "active" : ""} onClick={() => setTab("household")} type="button">
            <Users size={16} />
            Household
          </button>
          <button className={tab === "pantry" ? "active" : ""} onClick={() => setTab("pantry")} type="button">
            <Package size={16} />
            Pantry
          </button>
          <button className={tab === "shopping" ? "active" : ""} onClick={() => setTab("shopping")} type="button">
            <ShoppingCart size={16} />
            Shopping
          </button>
          <button className={tab === "recipes" ? "active" : ""} onClick={() => setTab("recipes")} type="button">
            <BookOpen size={16} />
            Recipes
          </button>
          <button className={tab === "theme" ? "active" : ""} onClick={() => setTab("theme")} type="button">
            <Palette size={16} />
            Theme
          </button>
          <button className={tab === "status" ? "active" : ""} onClick={() => setTab("status")} type="button">
            <Shield size={16} />
            Status
          </button>
          {isAdmin ? (
            <button className={tab === "admin" ? "active" : ""} onClick={() => setTab("admin")} type="button">
              <Settings size={16} />
              Admin
            </button>
          ) : null}
          <button className={tab === "data" ? "active" : ""} onClick={() => setTab("data")} type="button">
            <Database size={16} />
            Data
          </button>
        </div>
      </section>

      {tab === "profile" ? (
        <section className="panel">
          <div className="section-heading">
            <h2>Profile</h2>
            <UserCircle size={20} />
          </div>
          <dl className="settings-list">
            <div><dt>Email</dt><dd>{user.email}</dd></div>
            <div><dt>Name</dt><dd>{user.display_name}</dd></div>
          </dl>
          <button className="secondary-button settings-action" onClick={onSignOut} type="button">
            <LogOut size={18} />
            Sign out
          </button>
        </section>
      ) : null}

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

      {tab === "pantry" ? (
        <PantryView
          foods={foods}
          households={households}
          token={token}
          onChanged={onChanged}
          onError={onError}
        />
      ) : null}

      {tab === "shopping" ? (
        <ShoppingListsView
          foods={foods}
          households={households}
          token={token}
          onChanged={onChanged}
          onError={onError}
        />
      ) : null}

      {tab === "recipes" ? (
        <RecipesView
          foods={foods}
          households={households}
          token={token}
          onChanged={onChanged}
          onError={onError}
        />
      ) : null}

      {tab === "theme" ? (
        <section className="panel">
          <div className="section-heading">
            <h2>Theme</h2>
            <Palette size={20} />
          </div>
          <ThemeSelector />
        </section>
      ) : null}

      {tab === "status" ? (
        <StatusView
          adminSettings={adminSettings}
          adminProviderStatus={adminProviderStatus}
          aiStatus={aiStatus}
          externalRecipeProviders={externalRecipeProviders}
          federation={federation}
          healthProviders={healthProviders}
          onRefresh={onRefresh}
          serverStatus={serverStatus}
          user={user}
        />
      ) : null}

      {tab === "admin" && isAdmin ? (
        <AdminView
          user={user}
          adminSettings={adminSettings}
          adminProviderStatus={adminProviderStatus}
          federation={federation}
        />
      ) : null}

      {tab === "data" ? (
        <section className="panel">
          <div className="section-heading">
            <h2>Data</h2>
            <Database size={20} />
          </div>
          <dl className="settings-list">
            <div><dt>Export</dt><dd>planned</dd></div>
            <div><dt>Import</dt><dd>planned</dd></div>
            <div><dt>Delete account</dt><dd>planned</dd></div>
          </dl>
        </section>
      ) : null}
    </section>
  );
}
