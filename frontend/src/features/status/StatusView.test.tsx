import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { AdminProviderStatus, HealthProvider, User } from "../../types";
import { StatusView } from "./StatusView";

describe("StatusView provider visibility", () => {
  it("uses safe provider summaries for normal users", () => {
    render(
      <StatusView
        adminSettings={null}
        adminProviderStatus={[adminProvider()]}
        aiStatus={{
          enabled: false,
          provider_mode: "disabled",
          custom_endpoint_configured: false,
          auto_save_allowed: false
        }}
        externalRecipeProviders={[{
          id: "themealdb",
          name: "TheMealDB",
          enabled: true,
          status: "available"
        }]}
        federation={{
          enabled: false,
          private_by_default: true,
          shared_data_classes: [],
          never_shared_automatically: []
        }}
        healthProviders={[healthProvider("mock", "Mock Provider"), healthProvider("garmin", "Garmin")]}
        onRefresh={vi.fn()}
        serverStatus="online"
        user={user({ is_admin: false })}
      />
    );

    expect(screen.getByText("User registration")).toBeInTheDocument();
    expect(screen.queryByText("User role")).not.toBeInTheDocument();
    expect(screen.queryByText("Mock Provider")).not.toBeInTheDocument();
    expect(screen.getByText("Garmin")).toBeInTheDocument();
    expect(screen.getByText("not connected")).toBeInTheDocument();
    expect(screen.queryByText("GARMIN_CLIENT_ID is not configured")).not.toBeInTheDocument();
    expect(screen.queryByText("Diagnostics")).not.toBeInTheDocument();
  });

  it("shows admin provider notes to admin users", () => {
    render(
      <StatusView
        adminSettings={{
          app_mode: "local",
          registration_mode: "first_user_then_invite",
          allow_public_registration: false,
          feature_defaults: {},
          runtime_settings: {}
        }}
        adminProviderStatus={[adminProvider()]}
        aiStatus={null}
        externalRecipeProviders={[]}
        federation={null}
        healthProviders={[]}
        onRefresh={vi.fn()}
        serverStatus="online"
        user={user({ is_admin: true, role: "admin" })}
      />
    );

    expect(screen.getByText("Garmin")).toBeInTheDocument();
    expect(screen.getByText("GARMIN_CLIENT_ID is not configured")).toBeInTheDocument();
    expect(screen.getByText("Diagnostics")).toBeInTheDocument();
  });
});

function user(overrides: Partial<User>): User {
  return {
    id: "user-1",
    email: "user@example.com",
    display_name: "User",
    is_admin: false,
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

function healthProvider(id: string, displayName: string): HealthProvider {
  return {
    id,
    display_name: displayName,
    enabled: true,
    configured: false,
    status: "available",
    connection_mode: "oauth_pending",
    supports_sync: false,
    capabilities: [],
    privacy_note: "Test provider",
    last_synced_at: null
  };
}
