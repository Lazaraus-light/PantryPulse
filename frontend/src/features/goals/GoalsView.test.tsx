import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Goal } from "../../types";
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
    const user = userEvent.setup();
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
        onSaved={onSaved}
        onError={vi.fn()}
      />
    );

    const calories = screen.getByLabelText("Calories");
    await user.clear(calories);
    await user.type(calories, "2400");
    await user.click(screen.getByRole("button", { name: /save targets/i }));

    await waitFor(() => {
      expect(apiMock.updateGoal).toHaveBeenCalledWith("token-1", {
        target_calories: 2400,
        protein_g: 120,
        carbs_g: 300,
        fat_g: 80,
        fiber_g: 30,
        step_goal: 8000,
        goal_type: "maintenance"
      });
    });
    expect(onSaved).toHaveBeenCalledWith(savedGoal);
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
