import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Goal, User } from "../../types";
import { GoalsView } from "./GoalsView";

const apiMock = vi.hoisted(() => ({
  updateGoal: vi.fn()
}));

vi.mock("../../services/api", () => ({
  api: apiMock
}));

describe("GoalsView macro percentages", () => {
  beforeEach(() => {
    apiMock.updateGoal.mockReset();
  });

  it("shows stored macro gram goals as calorie percentages", () => {
    render(
      <GoalsView
        goal={goal()}
        token="token-1"
        user={user()}
        onSaved={vi.fn()}
        onError={vi.fn()}
      />
    );

    expect(screen.getByLabelText("Protein %")).toHaveValue(20);
    expect(screen.getByLabelText("Carbs %")).toHaveValue(50);
    expect(screen.getByLabelText("Fat %")).toHaveValue(30);
    expect(screen.getByText("100% allocated")).toBeInTheDocument();
  });

  it("saves percentages as calorie-scaled grams for the backend goal API", async () => {
    const actor = userEvent.setup();
    const onSaved = vi.fn();
    const savedGoal = goal({
      target_calories: 2400,
      protein_g: 120,
      carbs_g: 300,
      fat_g: 80
    });
    apiMock.updateGoal.mockResolvedValue(savedGoal);

    render(
      <GoalsView
        goal={goal()}
        token="token-1"
        user={user()}
        onSaved={onSaved}
        onError={vi.fn()}
      />
    );

    const calories = screen.getByLabelText("Calories");
    await actor.clear(calories);
    await actor.type(calories, "2400");
    await actor.click(screen.getByRole("button", { name: /save targets/i }));

    await waitFor(() => {
      expect(apiMock.updateGoal).toHaveBeenCalledWith("token-1", {
        target_calories: 2400,
        protein_g: 120,
        carbs_g: 300,
        fat_g: 80,
        fiber_g: 30,
        step_goal: 8000,
        goal_type: "maintenance",
        activity_level: "moderate",
        goal_pace_kg_per_week: 0
      });
    });
    expect(onSaved).toHaveBeenCalledWith(savedGoal);
  });

  it("applies profile-aware calorie and macro suggestions without saving immediately", async () => {
    const userInput = userEvent.setup();

    render(
      <GoalsView
        goal={goal()}
        token="token-1"
        user={user({ weight_kg: 80, height_cm: 180, body_fat_percent: 20 })}
        onSaved={vi.fn()}
        onError={vi.fn()}
      />
    );

    expect(screen.getByText("Suggested 2725 kcal/day")).toBeInTheDocument();
    await userInput.click(screen.getByRole("button", { name: /apply suggestion/i }));

    expect(screen.getByLabelText("Calories")).toHaveValue(2725);
    expect(screen.getByLabelText("Protein %")).toHaveValue(25);
    expect(screen.getByLabelText("Carbs %")).toHaveValue(45);
    expect(screen.getByLabelText("Fat %")).toHaveValue(30);
    expect(apiMock.updateGoal).not.toHaveBeenCalled();
  });
});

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
    updated_at: "2026-05-15T00:00:00Z",
    ...overrides
  };
}

function user(overrides: Partial<User> = {}): User {
  return {
    id: "user-1",
    email: "member@example.com",
    display_name: "Member User",
    is_admin: false,
    must_change_password: false,
    ...overrides
  };
}
