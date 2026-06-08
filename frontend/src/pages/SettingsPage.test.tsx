import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { Goal, User } from "../types";
import { SettingsPage } from "./SettingsPage";

describe("SettingsPage role visibility", () => {
  it("does not show role labels or admin navigation to normal users", () => {
    render(
      <SettingsPage
        adminSettings={null}
        adminProviderStatus={[]}
        aiStatus={null}
        externalRecipeProviders={[]}
        federation={null}
        foods={[]}
        goal={goal()}
        healthProviders={[]}
        households={[]}
        serverStatus="online"
        token="token-1"
        user={user({ is_admin: false, role: "member" })}
        onChanged={vi.fn()}
        onError={vi.fn()}
        onGoalSaved={vi.fn()}
        onRefresh={vi.fn()}
        onUserSaved={vi.fn()}
        onSignOut={vi.fn()}
      />
    );

    expect(screen.getByText("member@example.com")).toBeInTheDocument();
    expect(screen.getByText("Member User")).toBeInTheDocument();
    expect(screen.queryByText("Role")).not.toBeInTheDocument();
    expect(screen.queryByText("member")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /admin/i })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /status/i })).not.toBeInTheDocument();
  });

  it("shows admin navigation only to admin users", () => {
    render(
      <SettingsPage
        adminSettings={null}
        adminProviderStatus={[]}
        aiStatus={null}
        externalRecipeProviders={[]}
        federation={null}
        foods={[]}
        goal={goal()}
        healthProviders={[]}
        households={[]}
        serverStatus="online"
        token="token-1"
        user={user({ is_admin: true, role: "admin" })}
        onChanged={vi.fn()}
        onError={vi.fn()}
        onGoalSaved={vi.fn()}
        onRefresh={vi.fn()}
        onUserSaved={vi.fn()}
        onSignOut={vi.fn()}
      />
    );

    expect(screen.getByRole("button", { name: /admin/i })).toBeInTheDocument();
  });

  it("shows BMI and BMR estimates from profile metrics", () => {
    render(
      <SettingsPage
        adminSettings={null}
        adminProviderStatus={[]}
        aiStatus={null}
        externalRecipeProviders={[]}
        federation={null}
        foods={[]}
        goal={goal()}
        healthProviders={[]}
        households={[]}
        serverStatus="online"
        token="token-1"
        user={user({
          body_fat_percent: 20,
          birth_year: new Date().getFullYear() - 36,
          height_cm: 180,
          sex_for_bmr: "male",
          weight_kg: 80
        })}
        onChanged={vi.fn()}
        onError={vi.fn()}
        onGoalSaved={vi.fn()}
        onRefresh={vi.fn()}
        onUserSaved={vi.fn()}
        onSignOut={vi.fn()}
      />
    );

    expect(screen.getByText("24.7 (healthy range)")).toBeInTheDocument();
    expect(screen.getByText(/1750 kcal\/day/)).toBeInTheDocument();
  });
});

function user(overrides: Partial<User>): User {
  return {
    id: "user-1",
    email: "member@example.com",
    display_name: "Member User",
    is_admin: false,
    must_change_password: false,
    ...overrides
  };
}

function goal(overrides: Partial<Goal> = {}): Goal {
  return {
    id: "goal-1",
    target_calories: 2000,
    protein_g: 100,
    carbs_g: 250,
    fat_g: 66.7,
    fiber_g: 30,
    step_goal: 8000,
    goal_type: "maintenance",
    updated_at: "2026-05-17T00:00:00Z",
    ...overrides
  };
}
