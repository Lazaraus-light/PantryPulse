import { StatusPill } from "../../components/ui";
import type { AdminProviderStatus } from "../../types";

type ProviderStatusListProps = {
  adminProviders?: AdminProviderStatus[];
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
  adminProviders = []
}: ProviderStatusListProps) {
  const items = adminProviders.map(adminProviderToItem);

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
            {item.notes?.length ? (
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
