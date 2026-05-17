import { StatusPill } from "../../components/ui";
import type { AdminProviderStatus, AiStatus, ExternalRecipeProvider, HealthProvider } from "../../types";

type ProviderStatusListProps = {
  adminProviders?: AdminProviderStatus[];
  aiStatus?: AiStatus | null;
  externalRecipeProviders?: ExternalRecipeProvider[];
  featureDefaults?: Record<string, boolean>;
  healthProviders?: HealthProvider[];
  includeAdminOnly?: boolean;
  mode: "status" | "admin";
};

type ProviderStatusItem = {
  id: string;
  name: string;
  detail: string;
  enabled: boolean;
  configured?: boolean;
  available?: boolean;
  notes?: string[];
};

export function ProviderStatusList({
  adminProviders = [],
  aiStatus,
  externalRecipeProviders = [],
  featureDefaults = {},
  healthProviders = [],
  includeAdminOnly = false,
  mode
}: ProviderStatusListProps) {
  const items = mode === "admin"
    ? adminProviders.map(adminProviderToItem)
    : safeProviderItems({
        aiStatus,
        externalRecipeProviders,
        featureDefaults,
        healthProviders,
        includeAdminOnly
      });

  if (items.length === 0) {
    return <p className="empty-state">Provider status is not loaded.</p>;
  }

  return (
    <div className="provider-grid">
      {items.map((item) => (
        <article className="provider-row" key={item.id}>
          <div>
            <strong>{item.name}</strong>
            <span>{item.detail}</span>
            {mode === "admin" && item.notes?.length ? (
              <ul className="provider-notes">
                {item.notes.map((note) => (
                  <li key={`${item.id}-${note}`}>{note}</li>
                ))}
              </ul>
            ) : null}
          </div>
          <StatusPill label={pillLabel(item)} tone={pillTone(item)} />
        </article>
      ))}
    </div>
  );
}

function adminProviderToItem(provider: AdminProviderStatus): ProviderStatusItem {
  return {
    id: provider.id,
    name: provider.name,
    detail: `${provider.kind} / ${provider.status}`,
    enabled: provider.enabled,
    configured: provider.configured,
    available: provider.available,
    notes: provider.admin_notes
  };
}

function safeProviderItems({
  aiStatus,
  externalRecipeProviders,
  featureDefaults,
  healthProviders,
  includeAdminOnly
}: {
  aiStatus?: AiStatus | null;
  externalRecipeProviders: ExternalRecipeProvider[];
  featureDefaults: Record<string, boolean>;
  healthProviders: HealthProvider[];
  includeAdminOnly: boolean;
}): ProviderStatusItem[] {
  const items: ProviderStatusItem[] = [
    {
      id: "open_food_facts",
      name: "Open Food Facts",
      detail: "barcode lookup",
      enabled: true,
      configured: true,
      available: true
    },
    {
      id: "ocr",
      name: "OCR",
      detail: featureDefaults.ocr_enabled === false ? "disabled" : "review drafts",
      enabled: featureDefaults.ocr_enabled !== false,
      configured: true,
      available: featureDefaults.ocr_enabled !== false
    },
    {
      id: "ai",
      name: "AI",
      detail: aiStatus?.enabled ? aiStatus.provider_mode : "disabled",
      enabled: Boolean(aiStatus?.enabled),
      configured: Boolean(aiStatus?.custom_endpoint_configured || aiStatus?.provider_mode === "local"),
      available: Boolean(aiStatus?.enabled)
    }
  ];

  const recipeProviders = externalRecipeProviders.length > 0
    ? externalRecipeProviders
    : [{ id: "themealdb", name: "TheMealDB", enabled: true, status: "available" }];
  for (const provider of recipeProviders) {
    items.push({
      id: `recipe-${provider.id}`,
      name: provider.name,
      detail: "recipe import",
      enabled: provider.enabled,
      configured: provider.enabled,
      available: provider.enabled && provider.status !== "disabled"
    });
  }

  for (const provider of healthProviders) {
    if (!includeAdminOnly && provider.id === "mock") {
      continue;
    }
    const connected = provider.status === "connected" || Boolean(provider.last_synced_at);
    items.push({
      id: `health-${provider.id}`,
      name: provider.display_name,
      detail: connected ? "connected" : "not connected",
      enabled: provider.enabled,
      configured: connected,
      available: provider.enabled && connected
    });
  }

  return items;
}

function pillLabel(item: ProviderStatusItem) {
  if (!item.enabled) {
    return "off";
  }
  if (item.available) {
    return "ok";
  }
  if (item.configured === false) {
    return "setup";
  }
  return "check";
}

function pillTone(item: ProviderStatusItem) {
  if (!item.enabled) {
    return "neutral" as const;
  }
  if (item.available) {
    return "good" as const;
  }
  return "warn" as const;
}
