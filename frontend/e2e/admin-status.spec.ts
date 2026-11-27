import { expect, test, type Page, type Route } from "@playwright/test";

// API paths the app requested that these mocks don't answer. Checked after
// every test so new endpoints can't silently break the page under test.
let unhandledApiPaths: string[] = [];

test.beforeEach(() => {
  unhandledApiPaths = [];
});

test.afterEach(() => {
  expect(unhandledApiPaths, "API calls without a mock").toEqual([]);
});

test("normal users do not see role labels or admin navigation", async ({ page }) => {
  await bootAs(page, user({ is_admin: false }));

  await page.goto("/#/settings");

  await expect(page.getByText("member@example.com")).toBeVisible();
  await expect(page.getByText("Member User")).toBeVisible();
  await expect(page.getByText("Role")).toHaveCount(0);
  await expect(page.getByText("member", { exact: true })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Admin" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Status" })).toHaveCount(0);
  await expect(page.getByText("Diagnostics")).toHaveCount(0);
});

test("admin users see status and provider details under Settings > Admin", async ({ page }) => {
  await bootAs(page, user({
    email: "admin@example.com",
    display_name: "Admin User",
    is_admin: true,
    role: "admin"
  }));

  await page.goto("/#/settings");
  await page.getByRole("button", { name: "Admin" }).click();

  await expect(page.getByRole("heading", { name: "Admin status" })).toBeVisible();

  // Provider details live in the Integrations section.
  await page.getByRole("button", { name: "Integrations" }).click();
  await expect(page.getByRole("heading", { name: "Provider status" })).toBeVisible();
  await expect(page.getByText("Garmin", { exact: true })).toBeVisible();
  await expect(page.getByText("GARMIN_CLIENT_ID is not configured")).toBeVisible();

  // API and runtime details live in the Diagnostics section.
  await page.getByRole("button", { name: "Diagnostics" }).click();
  await expect(page.getByText("OpenAPI")).toBeVisible();
  await expect(page.getByRole("heading", { name: "Diagnostics" })).toBeVisible();
});

test("health page keeps provider copy user-facing", async ({ page }) => {
  await bootAs(page, user({ is_admin: false }));

  await page.goto("/#/health");

  await expect(page.getByRole("heading", { name: "Connections" })).toBeVisible();
  await expect(page.getByText(/Garmin is not connected/)).toBeVisible();
  await expect(page.getByText("Mock Provider")).toHaveCount(0);
  await expect(page.getByText(/oauth/i)).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Sync demo data" })).toHaveCount(0);
});

test("health data can't be logged until the user consents", async ({ page }) => {
  const consentUpdates: unknown[] = [];
  await bootAs(page, user({ is_admin: false }), { healthConsent: false, consentUpdates });

  await page.goto("/#/health");

  await expect(page.getByRole("heading", { name: "Health data consent" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Log health data" })).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Connections" })).toHaveCount(0);

  const give = page.getByRole("button", { name: "Give consent" });
  await expect(give).toBeDisabled();
  await page.getByRole("checkbox", { name: /I consent to PantryPulse processing my health data/ }).check();
  await give.click();

  await expect(page.getByRole("heading", { name: "Log health data" })).toBeVisible();
  expect(consentUpdates).toEqual([{ consent: true }]);
});

test("withdrawing consent warns that registered health data will be removed", async ({ page }) => {
  const consentUpdates: unknown[] = [];
  await bootAs(page, user({ is_admin: false }), { healthConsent: true, consentUpdates });

  await page.goto("/#/settings");
  await page.getByRole("button", { name: "Data" }).click();

  await expect(page.getByText(/By withdrawing consent, we are forced to remove the health data you have already registered/)).toBeVisible();
  page.once("dialog", (dialog) => {
    expect(dialog.message()).toContain("forced to remove the health data you have already registered");
    void dialog.accept();
  });
  await page.getByRole("button", { name: "Withdraw consent" }).click();

  await expect(page.getByText(/will be permanently deleted on/)).toBeVisible();
  expect(consentUpdates).toEqual([{ consent: false }]);
});

type BootOptions = {
  healthConsent?: boolean;
  /** Collects the bodies of PUT /account/health-consent requests. */
  consentUpdates?: unknown[];
};

async function bootAs(page: Page, currentUser: TestUser, options: BootOptions = {}) {
  let consent = healthConsentStatus(options.healthConsent ?? true);
  await page.route("**/api/**", async (route) => {
    const url = new URL(route.request().url());
    const path = url.pathname.replace(/^\/api/, "");

    if (path === "/health/live") {
      return json(route, { status: "ok" });
    }
    if (path === "/federation/status") {
      return json(route, federation());
    }
    if (path === "/auth/me") {
      return json(route, currentUser);
    }
    if (path === "/account/health-consent") {
      if (route.request().method() === "PUT") {
        const update = route.request().postDataJSON() as { consent: boolean };
        options.consentUpdates?.push(update);
        consent = update.consent
          ? healthConsentStatus(true)
          : { ...healthConsentStatus(false), purge_after: "2026-05-19T12:00:00Z" };
      }
      return json(route, consent);
    }
    if (path === "/guidance/today") {
      return json(route, guidance());
    }
    if (path === "/meal-plans" || path === "/leftovers" || path === "/auth/invitations") {
      return json(route, []);
    }
    if (path === "/health/trends") {
      return json(route, healthTrends());
    }
    if (path === "/meals/daily") {
      return json(route, dailyMeals());
    }
    if (path === "/goals/current") {
      return json(route, goal());
    }
    if (path === "/foods") {
      return json(route, []);
    }
    if (path === "/health/daily") {
      return json(route, dailyHealth());
    }
    if (path === "/health/providers") {
      return json(route, healthProviders());
    }
    if (path === "/recipes/external/providers") {
      return json(route, externalRecipeProviders());
    }
    if (path === "/ocr/drafts") {
      return json(route, []);
    }
    if (path === "/ai/status") {
      return json(route, aiStatus());
    }
    if (path === "/households") {
      return json(route, []);
    }
    if (path === "/admin/settings") {
      return currentUser.is_admin
        ? json(route, adminSettings())
        : json(route, { error: "admin access required" }, 403);
    }
    if (path === "/admin/provider-status") {
      return currentUser.is_admin
        ? json(route, adminProviderStatus())
        : json(route, { error: "admin access required" }, 403);
    }

    unhandledApiPaths.push(path);
    return json(route, { error: `unhandled ${path}` }, 404);
  });

  await page.addInitScript((token) => {
    window.localStorage.setItem("pantrypulse.token", token);
  }, currentUser.is_admin ? "admin-token" : "member-token");
}

function json(route: Route, body: unknown, status = 200) {
  return route.fulfill({
    status,
    contentType: "application/json",
    body: JSON.stringify(body)
  });
}

type TestUser = {
  id: string;
  email: string;
  display_name: string;
  is_admin: boolean;
  role?: string;
};

function user(overrides: Partial<TestUser>): TestUser {
  return {
    id: "user-1",
    email: "member@example.com",
    display_name: "Member User",
    is_admin: false,
    ...overrides
  };
}

function federation() {
  return {
    enabled: false,
    private_by_default: true,
    shared_data_classes: [],
    never_shared_automatically: ["food_logs", "exact_body_weight"]
  };
}

function dailyMeals() {
  return {
    date: "2026-05-17",
    totals: {
      calories: 0,
      protein_g: 0,
      carbs_g: 0,
      fat_g: 0,
      fiber_g: 0
    },
    meals: []
  };
}

function goal() {
  return {
    id: "goal-1",
    target_calories: 2000,
    protein_g: 100,
    carbs_g: 250,
    fat_g: 66.7,
    fiber_g: 30,
    step_goal: 8000,
    goal_type: "maintenance",
    updated_at: "2026-05-17T00:00:00Z"
  };
}

function dailyHealth() {
  return {
    date: "2026-05-17",
    totals: {
      steps: 0,
      calories_burned: 0,
      workout_minutes: 0,
      sleep_minutes: 0,
      latest_weight_kg: null,
      latest_body_fat_percent: null
    },
    samples: []
  };
}

function healthProviders() {
  return [
    {
      id: "mock",
      display_name: "Mock Provider",
      enabled: true,
      configured: true,
      status: "available",
      connection_mode: "local_mock",
      supports_sync: true,
      capabilities: ["steps"],
      privacy_note: "Local validation provider.",
      last_synced_at: null
    },
    {
      id: "garmin",
      display_name: "Garmin",
      enabled: true,
      configured: false,
      status: "available",
      connection_mode: "oauth_pending",
      supports_sync: false,
      capabilities: ["steps"],
      privacy_note: "OAuth provider slot.",
      last_synced_at: null
    }
  ];
}

function externalRecipeProviders() {
  return [
    {
      id: "themealdb",
      name: "TheMealDB",
      enabled: true,
      status: "available"
    }
  ];
}

function aiStatus() {
  return {
    enabled: false,
    provider_mode: "disabled",
    custom_endpoint_configured: false,
    auto_save_allowed: false
  };
}

function adminSettings() {
  return {
    app_mode: "local",
    registration_mode: "first_user_then_invite",
    allow_public_registration: false,
    feature_defaults: {
      ocr_enabled: true,
      ai_assist_enabled: false,
      recipe_providers_enabled: true
    },
    runtime_settings: {}
  };
}

function adminProviderStatus() {
  return {
    providers: [
      {
        id: "garmin",
        name: "Garmin",
        kind: "health",
        enabled: false,
        configured: false,
        available: false,
        status: "not configured",
        last_checked_at: null,
        admin_notes: ["GARMIN_CLIENT_ID is not configured"]
      }
    ]
  };
}

function healthConsentStatus(consent: boolean) {
  return {
    consent,
    updated_at: consent ? "2026-05-01T10:00:00Z" : null,
    purge_after: null,
    purged_at: null
  };
}

function macroProgress() {
  return { consumed: 0, target: 0, remaining: 0, percent: 0 };
}

function guidance() {
  return {
    date: "2026-05-17",
    summary: "",
    totals: { calories: 0, protein_g: 0, carbs_g: 0, fat_g: 0, fiber_g: 0 },
    calories: macroProgress(),
    protein_g: macroProgress(),
    carbs_g: macroProgress(),
    fat_g: macroProgress(),
    fiber_g: macroProgress(),
    items: [],
    recipes: []
  };
}

function healthTrends() {
  const summary = { latest: null, change: null, average: null, points: 0 };
  return {
    days: 30,
    start_date: "2026-04-18",
    end_date: "2026-05-17",
    weight: summary,
    body_fat: summary,
    points: []
  };
}
