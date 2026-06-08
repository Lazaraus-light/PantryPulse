import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { AdminProviderStatus, AdminSettings, AiStatus, ExternalRecipeProvider, FederationStatus, HealthProvider, User } from "../../types";
import { AdminView, buildAdminActionItems } from "./AdminView";

describe("AdminView status visibility", () => {
  it("blocks non-admin users when rendered directly", () => {
    render(
      <AdminView
        adminProviderStatus={[]}
        adminSettings={null}
        aiStatus={null}
        externalRecipeProviders={[]}
        federation={null}
        healthProviders={[]}
        token="token-1"
        onChanged={vi.fn()}
        onError={vi.fn()}
        onRefresh={vi.fn()}
        serverStatus="online"
        user={user({ is_admin: false })}
      />
    );

    expect(screen.getByText("Admin access is required.")).toBeInTheDocument();
    expect(screen.queryByText("Provider status")).not.toBeInTheDocument();
    expect(screen.queryByText("Diagnostics")).not.toBeInTheDocument();
  });

  it("shows technical status and provider notes to admin users", () => {
    render(
      <AdminView
        adminProviderStatus={[adminProvider()]}
        adminSettings={adminSettings()}
        aiStatus={aiStatus()}
        externalRecipeProviders={[externalRecipeProvider()]}
        federation={federation()}
        healthProviders={[healthProvider()]}
        token="token-1"
        onChanged={vi.fn()}
        onError={vi.fn()}
        onRefresh={vi.fn()}
        serverStatus="online"
        user={user({ is_admin: true, role: "admin" })}
      />
    );

    expect(screen.getByText("Admin status")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Overview" })).toBeInTheDocument();
    expect(screen.getByText("Operations queue")).toBeInTheDocument();
    expect(screen.getByText("Garmin setup")).toBeInTheDocument();
    expect(screen.getByText("Provider attention")).toBeInTheDocument();
    expect(screen.queryByText("Provider status")).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Integrations" }));
    expect(screen.getByText("Provider summary")).toBeInTheDocument();
    expect(screen.getByText("Provider status")).toBeInTheDocument();
    expect(screen.getByText("Garmin")).toBeInTheDocument();
    expect(screen.getByText("GARMIN_CLIENT_ID is not configured")).toBeInTheDocument();
    expect(screen.getByText("1 of 1 providers shown")).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Filter"), { target: { value: "needs_setup" } });
    expect(screen.getByText("1 of 1 providers shown")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Diagnostics" }));
    expect(screen.getByText("OpenAPI")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Diagnostics" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Security" }));
    expect(screen.getByText("Security notes")).toBeInTheDocument();
    expect(screen.getByText("Provider diagnostics")).toBeInTheDocument();
  });
});

describe("buildAdminActionItems", () => {
  it("prioritizes offline backend, unsafe sharing, and provider setup issues", () => {
    const items = buildAdminActionItems({
      adminProviderStatus: [adminProvider({ enabled: true, available: false })],
      adminSettings: adminSettings({ allow_public_registration: true }),
      aiStatus: aiStatus({ enabled: true, provider_mode: "custom", custom_endpoint_configured: false }),
      federation: federation({ private_by_default: false }),
      serverStatus: "offline"
    });

    expect(items.map((item) => item.id)).toEqual([
      "backend-status",
      "federation-privacy",
      "ai-endpoint",
      "provider-garmin",
      "public-registration"
    ]);
  });

  it("returns no actions when admin state is healthy", () => {
    expect(buildAdminActionItems({
      adminProviderStatus: [adminProvider({ enabled: true, configured: true, available: true, admin_notes: [] })],
      adminSettings: adminSettings(),
      aiStatus: aiStatus(),
      federation: federation(),
      serverStatus: "online"
    })).toEqual([]);
  });
});

function user(overrides: Partial<User>): User {
  return {
    id: "user-1",
    email: "user@example.com",
    display_name: "User",
    is_admin: false,
    must_change_password: false,
    ...overrides
  };
}

function adminSettings(overrides: Partial<AdminSettings> = {}): AdminSettings {
  return {
    app_mode: "local",
    registration_mode: "first_user_then_invite",
    allow_public_registration: false,
    feature_defaults: {},
    runtime_settings: {},
    ...overrides
  };
}

function adminProvider(overrides: Partial<AdminProviderStatus> = {}): AdminProviderStatus {
  return {
    id: "garmin",
    name: "Garmin",
    kind: "health",
    enabled: false,
    configured: false,
    available: false,
    status: "not configured",
    last_checked_at: null,
    admin_notes: ["GARMIN_CLIENT_ID is not configured"],
    ...overrides
  };
}

function aiStatus(overrides: Partial<AiStatus> = {}): AiStatus {
  return {
    enabled: false,
    provider_mode: "disabled",
    custom_endpoint_configured: false,
    auto_save_allowed: false,
    ...overrides
  };
}

function federation(overrides: Partial<FederationStatus> = {}): FederationStatus {
  return {
    enabled: false,
    private_by_default: true,
    shared_data_classes: [],
    never_shared_automatically: ["food_logs"],
    ...overrides
  };
}

function externalRecipeProvider(overrides: Partial<ExternalRecipeProvider> = {}): ExternalRecipeProvider {
  return {
    id: "themealdb",
    name: "TheMealDB",
    enabled: true,
    status: "available",
    ...overrides
  };
}

function healthProvider(overrides: Partial<HealthProvider> = {}): HealthProvider {
  return {
    id: "garmin",
    display_name: "Garmin",
    enabled: true,
    configured: false,
    status: "available",
    connection_mode: "oauth_pending",
    supports_sync: false,
    capabilities: [],
    privacy_note: "Test provider",
    last_synced_at: null,
    ...overrides
  };
}
