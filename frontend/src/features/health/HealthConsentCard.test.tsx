import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "../../services/api";
import type { HealthConsentStatus } from "../../types";
import { HealthConsentCard, WITHDRAW_CONSENT_WARNING } from "./HealthConsentCard";

function status(overrides: Partial<HealthConsentStatus> = {}): HealthConsentStatus {
  return { consent: false, updated_at: null, purge_after: null, purged_at: null, ...overrides };
}

describe("HealthConsentCard", () => {
  afterEach(() => vi.restoreAllMocks());

  it("only gives consent after the user ticks the consent statement", async () => {
    const setConsent = vi.spyOn(api, "setHealthConsent").mockResolvedValue(status({ consent: true }));
    const onStatusChange = vi.fn();
    render(<HealthConsentCard token="t" status={status()} onStatusChange={onStatusChange} onError={vi.fn()} />);

    const give = screen.getByRole("button", { name: "Give consent" });
    expect(give).toBeDisabled();
    await userEvent.click(screen.getByRole("checkbox"));
    await userEvent.click(give);

    expect(setConsent).toHaveBeenCalledWith("t", true);
    await waitFor(() => expect(onStatusChange).toHaveBeenCalledWith(status({ consent: true })));
  });

  it("warns that withdrawing removes registered data and asks for confirmation", async () => {
    const setConsent = vi.spyOn(api, "setHealthConsent").mockResolvedValue(
      status({ purge_after: "2026-11-29T12:00:00Z" })
    );
    const confirm = vi.spyOn(window, "confirm").mockReturnValueOnce(false).mockReturnValueOnce(true);
    render(
      <HealthConsentCard
        token="t"
        status={status({ consent: true, updated_at: "2026-11-01T10:00:00Z" })}
        onStatusChange={vi.fn()}
        onError={vi.fn()}
      />
    );

    expect(screen.getByText(WITHDRAW_CONSENT_WARNING)).toBeInTheDocument();
    expect(WITHDRAW_CONSENT_WARNING).toMatch(/forced to remove the health data you have already registered/);

    await userEvent.click(screen.getByRole("button", { name: "Withdraw consent" }));
    expect(confirm).toHaveBeenCalledWith(expect.stringContaining(WITHDRAW_CONSENT_WARNING));
    expect(setConsent).not.toHaveBeenCalled();

    await userEvent.click(screen.getByRole("button", { name: "Withdraw consent" }));
    await waitFor(() => expect(setConsent).toHaveBeenCalledWith("t", false));
  });

  it("tells the user when their withdrawn data will be deleted", () => {
    render(
      <HealthConsentCard
        token="t"
        status={status({ purge_after: "2026-11-29T12:00:00Z" })}
        onStatusChange={vi.fn()}
        onError={vi.fn()}
      />
    );
    expect(screen.getByText(/will be permanently deleted on/)).toBeInTheDocument();
    expect(screen.getByText(/Give consent again before then to keep it/)).toBeInTheDocument();
  });
});
