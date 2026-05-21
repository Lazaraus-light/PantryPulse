import { useMemo, useState } from "react";
import { StatusPill } from "../../components/ui";
import type { AdminProviderStatus } from "../../types";

type ProviderStatusListProps = {
  adminProviders?: AdminProviderStatus[];
};

type ProviderFilter = "all" | "needs_setup" | "available" | "disabled";

type ProviderStatusItem = {
  id: string;
  name: string;
  detail: string;
  enabled: boolean;
  configured?: boolean;
  available?: boolean;
  notes?: string[];
  searchText: string;
};

export function ProviderStatusList({
  adminProviders = []
}: ProviderStatusListProps) {
  const [filter, setFilter] = useState<ProviderFilter>("all");
  const [query, setQuery] = useState("");
  const items = useMemo(() => adminProviders.map(adminProviderToItem), [adminProviders]);
  const filteredItems = useMemo(
    () => items.filter((item) => matchesFilter(item, filter, query)),
    [filter, items, query]
  );

  if (items.length === 0) {
    return <p className="empty-state">Provider status is not loaded.</p>;
  }

  return (
    <>
      <div className="provider-filter-row">
        <label>
          Search providers
          <input
            onChange={(event) => setQuery(event.target.value)}
            placeholder="Name, kind, status, or note"
            type="search"
            value={query}
          />
        </label>
        <label>
          Filter
          <select onChange={(event) => setFilter(event.target.value as ProviderFilter)} value={filter}>
            <option value="all">All providers</option>
            <option value="needs_setup">Needs setup</option>
            <option value="available">Available</option>
            <option value="disabled">Disabled</option>
          </select>
        </label>
      </div>
      <p className="provider-count">{filteredItems.length} of {items.length} providers shown</p>
      {filteredItems.length ? (
        <div className="provider-grid">
          {filteredItems.map((item) => (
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
      ) : (
        <p className="empty-state">No providers match the current filters.</p>
      )}
    </>
  );
}

function adminProviderToItem(provider: AdminProviderStatus): ProviderStatusItem {
  const lastChecked = formatCheckedAt(provider.last_checked_at);
  const detail = lastChecked ? `${provider.kind} / ${provider.status} / ${lastChecked}` : `${provider.kind} / ${provider.status}`;
  const notes = provider.admin_notes;
  return {
    id: provider.id,
    name: provider.name,
    detail,
    enabled: provider.enabled,
    configured: provider.configured,
    available: provider.available,
    notes,
    searchText: [provider.name, provider.kind, provider.status, lastChecked, ...notes].join(" ").toLowerCase()
  };
}

function matchesFilter(item: ProviderStatusItem, filter: ProviderFilter, query: string) {
  const normalizedQuery = query.trim().toLowerCase();
  if (normalizedQuery && !item.searchText.includes(normalizedQuery)) {
    return false;
  }
  if (filter === "needs_setup") {
    return needsSetup(item);
  }
  if (filter === "available") {
    return Boolean(item.enabled && item.available);
  }
  if (filter === "disabled") {
    return !item.enabled;
  }
  return true;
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

function needsSetup(item: ProviderStatusItem) {
  return item.configured === false || Boolean(item.enabled && !item.available) || Boolean(item.notes?.length);
}

function formatCheckedAt(value?: string | null) {
  if (!value) {
    return "";
  }
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return "";
  }
  return `checked ${date.toLocaleString()}`;
}
