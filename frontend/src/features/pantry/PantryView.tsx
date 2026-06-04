import { Package, Pencil, Plus, Save, ScanBarcode, Trash2, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { StatusPill } from "../../components/ui";
import { api } from "../../services/api";
import type {
  ExpiringPantryItem,
  Food,
  FoodDraftPayload,
  Household,
  PantryItem,
  PantryScoreResponse
} from "../../types";
import { confirmAction } from "../../utils/confirm";
import { FoodBarcodePicker } from "../add/FoodBarcodePicker";

type PantryDraft = {
  food_id: string;
  name: string;
  quantity: number;
  quantity_unit: string;
  storage_location: string;
  low_stock_threshold: number;
  expires_on: string;
  visibility: "private" | "household";
  household_id: string;
  notes: string;
};

const emptyDraft: PantryDraft = {
  food_id: "",
  name: "",
  quantity: 1,
  quantity_unit: "",
  storage_location: "",
  low_stock_threshold: 0,
  expires_on: "",
  visibility: "private",
  household_id: "",
  notes: ""
};

export function PantryView({
  foods,
  households,
  token,
  onChanged,
  onError
}: {
  foods: Food[];
  households: Household[];
  token: string;
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [items, setItems] = useState<PantryItem[]>([]);
  const [score, setScore] = useState<PantryScoreResponse | null>(null);
  const [expiringSoon, setExpiringSoon] = useState<ExpiringPantryItem[]>([]);
  const [draft, setDraft] = useState<PantryDraft>(emptyDraft);
  const [loading, setLoading] = useState(false);
  const [scannerOpen, setScannerOpen] = useState(false);

  const lowStockItems = useMemo(
    () => items.filter((item) => item.status === "active" && item.is_low_stock),
    [items]
  );
  const expiringItems = useMemo(
    () => items.filter((item) => item.status === "active" && item.expires_on && daysUntil(item.expires_on) <= 7),
    [items]
  );
  const pantryGroups = useMemo(() => groupPantryItems(items), [items]);

  useEffect(() => {
    void loadItems();
  }, [token]);

  async function loadItems() {
    setLoading(true);
    try {
      const [nextItems, nextScore, nextExpiringSoon] = await Promise.all([
        api.pantryItems(token),
        api.pantryScore(token),
        api.expiringPantryItems(token, 7)
      ]);
      setItems(nextItems);
      setScore(nextScore);
      setExpiringSoon(nextExpiringSoon);
    } catch (error) {
      onError(error);
    } finally {
      setLoading(false);
    }
  }

  async function loadReadiness() {
    try {
      const [nextScore, nextExpiringSoon] = await Promise.all([
        api.pantryScore(token),
        api.expiringPantryItems(token, 7)
      ]);
      setScore(nextScore);
      setExpiringSoon(nextExpiringSoon);
    } catch (error) {
      onError(error);
    }
  }

  async function createItem() {
    const selectedFood = foods.find((food) => food.id === draft.food_id);
    try {
      const item = await api.createPantryItem(token, {
        food_id: selectedFood?.id ?? null,
        name: selectedFood?.name ?? draft.name,
        quantity: draft.quantity,
        quantity_unit: draft.quantity_unit || selectedFood?.serving_size_unit || null,
        storage_location: draft.storage_location || null,
        low_stock_threshold: draft.low_stock_threshold || null,
        expires_on: draft.expires_on || null,
        visibility: draft.visibility,
        household_id: draft.visibility === "household" ? draft.household_id || null : null,
        notes: draft.notes || null
      });
      setItems((current) => [item, ...current]);
      setDraft(emptyDraft);
      await loadReadiness();
      await onChanged("Pantry item added.");
    } catch (error) {
      onError(error);
    }
  }

  async function addFoodToPantry(food: Food) {
    const item = await api.createPantryItem(token, {
      food_id: food.id,
      name: food.name,
      quantity: 1,
      quantity_unit: food.serving_size_unit || null,
      storage_location: null,
      low_stock_threshold: null,
      expires_on: null,
      visibility: "private",
      household_id: null,
      notes: null
    });
    setItems((current) => [item, ...current]);
    await loadReadiness();
    await onChanged("Scanned pantry item added.");
  }

  async function addDraftToPantry(foodDraft: FoodDraftPayload) {
    const food = await api.createFood(token, foodDraft);
    await addFoodToPantry(food);
  }

  async function updateItem(item: PantryItem, payload: Record<string, unknown>) {
    try {
      const updated = await api.updatePantryItem(token, item.id, payload);
      setItems((current) => current.map((entry) => (entry.id === updated.id ? updated : entry)));
      await loadReadiness();
    } catch (error) {
      onError(error);
    }
  }

  async function deleteItem(itemId: string) {
    if (!confirmAction("Remove this pantry item?")) {
      return;
    }
    try {
      await api.deletePantryItem(token, itemId);
      setItems((current) => current.filter((item) => item.id !== itemId));
      await loadReadiness();
      await onChanged("Pantry item removed.");
    } catch (error) {
      onError(error);
    }
  }

  return (
    <section className="view-stack">
      <section className="panel">
        <div className="section-heading">
          <h2>Pantry</h2>
          <StatusPill label={loading ? "loading" : `${items.length} items`} tone="neutral" icon={<Package size={14} />} />
        </div>
        <div className="pantry-readiness">
          <div className="pantry-readiness-score">
            <span>Readiness</span>
            <strong>{score ? `${score.score}%` : "--"}</strong>
            <StatusPill
              label={score ? pantryStatusLabel(score.status) : "loading"}
              tone={score ? pantryScoreTone(score.score) : "neutral"}
            />
          </div>
          <div className="pantry-readiness-details">
            {(score?.reasons ?? []).slice(0, 3).map((reason) => (
              <div className="pantry-reason" key={`${reason.label}-${reason.detail}`}>
                <StatusPill label={reason.label} tone={statusTone(reason.tone)} />
                <span>{reason.detail}</span>
              </div>
            ))}
          </div>
        </div>
        <div className="pantry-summary">
          <StatusPill label={`${lowStockItems.length} low stock`} tone={lowStockItems.length ? "warn" : "good"} />
          <StatusPill label={`${expiringItems.length} expiring soon`} tone={expiringItems.length ? "warn" : "good"} />
          {score ? <StatusPill label={`${score.expired_count} expired`} tone={score.expired_count ? "warn" : "good"} /> : null}
        </div>
        {score?.next_actions.length ? (
          <div className="pantry-next-actions">
            {score.next_actions.slice(0, 3).map((action) => (
              <span key={action}>{action}</span>
            ))}
          </div>
        ) : null}
        {expiringSoon.length ? (
          <div className="pantry-expiring-soon">
            <strong>Use soon</strong>
            {expiringSoon.slice(0, 4).map((entry) => (
              <span key={entry.item.id}>
                {entry.item.name} · {formatExpiringDays(entry.days_until_expiry)}
              </span>
            ))}
          </div>
        ) : null}
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Add item</h2>
          <button className="secondary-button compact-button" onClick={() => setScannerOpen((open) => !open)} type="button">
            <ScanBarcode size={16} />
            Scan
          </button>
        </div>
        {scannerOpen ? (
          <FoodBarcodePicker
            actionLabel="Add to pantry"
            token={token}
            onDraft={addDraftToPantry}
            onError={onError}
            onFood={addFoodToPantry}
          />
        ) : null}
        <div className="form-grid">
          <label>
            Food
            <select
              value={draft.food_id}
              onChange={(event) => {
                const food = foods.find((entry) => entry.id === event.target.value);
                setDraft({
                  ...draft,
                  food_id: event.target.value,
                  name: food?.name ?? draft.name,
                  quantity_unit: food?.serving_size_unit ?? draft.quantity_unit
                });
              }}
            >
              <option value="">Manual item</option>
              {foods.map((food) => (
                <option value={food.id} key={food.id}>{food.name}</option>
              ))}
            </select>
          </label>
          <label>
            Item name
            <input value={draft.name} onChange={(event) => setDraft({ ...draft, name: event.target.value })} />
          </label>
          <div className="number-grid">
            <label>
              Quantity
              <input type="number" min={0} value={draft.quantity} onChange={(event) => setDraft({ ...draft, quantity: Number(event.target.value) })} />
            </label>
            <label>
              Unit
              <input value={draft.quantity_unit} onChange={(event) => setDraft({ ...draft, quantity_unit: event.target.value })} />
            </label>
            <label>
              Low stock
              <input type="number" min={0} value={draft.low_stock_threshold} onChange={(event) => setDraft({ ...draft, low_stock_threshold: Number(event.target.value) })} />
            </label>
            <label>
              Expires
              <input type="date" value={draft.expires_on} onChange={(event) => setDraft({ ...draft, expires_on: event.target.value })} />
            </label>
          </div>
          <div className="number-grid">
            <label>
              Location
              <input value={draft.storage_location} onChange={(event) => setDraft({ ...draft, storage_location: event.target.value })} />
            </label>
            <label>
              Visibility
              <select value={draft.visibility} onChange={(event) => setDraft({ ...draft, visibility: event.target.value as PantryDraft["visibility"] })}>
                <option value="private">Private</option>
                <option value="household">Household</option>
              </select>
            </label>
            <label>
              Household
              <select
                value={draft.household_id}
                onChange={(event) => setDraft({ ...draft, household_id: event.target.value })}
                disabled={draft.visibility !== "household"}
              >
                <option value="">Select household</option>
                {households.map((household) => (
                  <option value={household.id} key={household.id}>{household.name}</option>
                ))}
              </select>
            </label>
          </div>
          <label>
            Notes
            <textarea rows={2} value={draft.notes} onChange={(event) => setDraft({ ...draft, notes: event.target.value })} />
          </label>
          <button className="primary-button" onClick={() => void createItem()} type="button">
            <Plus size={18} />
            Add pantry item
          </button>
        </div>
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Inventory</h2>
          <span>{items.filter((item) => item.status === "active").length} active</span>
        </div>
        <div className="pantry-items">
          {items.length === 0 ? (
            <p className="empty-state">No pantry items yet.</p>
          ) : (
            pantryGroups.map((group) => (
              <section className="pantry-group" key={group.location}>
                <div className="pantry-group-heading">
                  <strong>{group.label}</strong>
                  <span>{group.items.length} item{group.items.length === 1 ? "" : "s"}</span>
                </div>
                {group.items.map((item) => (
                  <PantryItemRow
                    item={item}
                    key={item.id}
                    onDelete={() => void deleteItem(item.id)}
                    onUpdate={(payload) => updateItem(item, payload)}
                  />
                ))}
              </section>
            ))
          )}
        </div>
      </section>
    </section>
  );
}

function PantryItemRow({
  item,
  onDelete,
  onUpdate
}: {
  item: PantryItem;
  onDelete: () => void;
  onUpdate: (payload: Record<string, unknown>) => Promise<void> | void;
}) {
  const [editing, setEditing] = useState(false);
  const [quantity, setQuantity] = useState(item.quantity ?? 0);
  const [quantityUnit, setQuantityUnit] = useState(item.quantity_unit ?? "");
  const [location, setLocation] = useState(item.storage_location ?? "");
  const [threshold, setThreshold] = useState(item.low_stock_threshold ?? 0);

  useEffect(() => {
    setQuantity(item.quantity ?? 0);
    setQuantityUnit(item.quantity_unit ?? "");
    setLocation(item.storage_location ?? "");
    setThreshold(item.low_stock_threshold ?? 0);
  }, [item.quantity, item.quantity_unit, item.storage_location, item.low_stock_threshold]);

  function resetDraft() {
    setQuantity(item.quantity ?? 0);
    setQuantityUnit(item.quantity_unit ?? "");
    setLocation(item.storage_location ?? "");
    setThreshold(item.low_stock_threshold ?? 0);
  }

  async function saveItem() {
    await onUpdate({
      quantity,
      quantity_unit: quantityUnit || null,
      storage_location: location || null,
      low_stock_threshold: threshold || null
    });
    setEditing(false);
  }

  return (
    <article className={`pantry-item ${item.is_low_stock ? "low" : ""}`}>
      <div>
        <strong>{item.name}</strong>
        <span>
          {formatPantryQuantity(item.quantity, item.quantity_unit)} · {item.storage_location || "No location"} · {item.expires_on ? `expires ${item.expires_on}` : "no expiry"}
        </span>
        {item.low_stock_threshold ? <span>Low stock at {formatPantryQuantity(item.low_stock_threshold, item.quantity_unit)}</span> : null}
        <div className="pantry-status-row">
          {item.is_low_stock ? <StatusPill label="low stock" tone="warn" /> : null}
          {pantryExpiryLabel(item) ? <StatusPill label={pantryExpiryLabel(item)} tone={pantryExpiryTone(item)} /> : null}
          {item.status !== "active" ? <StatusPill label={item.status} tone="neutral" /> : null}
        </div>
      </div>
      {editing ? (
        <>
          <div className="pantry-edit-fields">
            <label>
              Quantity
              <input type="number" min={0} value={quantity} onChange={(event) => setQuantity(Number(event.target.value))} aria-label={`${item.name} quantity`} />
            </label>
            <label>
              Unit
              <input value={quantityUnit} onChange={(event) => setQuantityUnit(event.target.value)} aria-label={`${item.name} unit`} />
            </label>
            <label>
              Location
              <input value={location} onChange={(event) => setLocation(event.target.value)} aria-label={`${item.name} location`} />
            </label>
            <label>
              Low stock
              <input type="number" min={0} value={threshold} onChange={(event) => setThreshold(Number(event.target.value))} aria-label={`${item.name} low stock threshold`} />
            </label>
          </div>
          <div className="row-actions pantry-row-actions">
            <button className="primary-button compact-button" onClick={() => void saveItem()} type="button">
              <Save size={15} />
              Save
            </button>
            <button
              className="secondary-button compact-button"
              onClick={() => {
                resetDraft();
                setEditing(false);
              }}
              type="button"
            >
              <X size={15} />
              Cancel
            </button>
          </div>
        </>
      ) : (
        <div className="row-actions pantry-row-actions">
          <button className="secondary-button compact-button" onClick={() => setEditing(true)} type="button">
            <Pencil size={15} />
            Edit
          </button>
          <button
            className="secondary-button compact-button"
            onClick={() => void onUpdate({ status: item.status === "active" ? "depleted" : "active" })}
            type="button"
          >
            {item.status === "active" ? "Deplete" : "Restore"}
          </button>
          <button className="icon-button danger" onClick={onDelete} type="button" aria-label={`Remove ${item.name}`}>
            <Trash2 size={17} />
          </button>
        </div>
      )}
    </article>
  );
}

function pantryScoreTone(score: number): "good" | "warn" | "neutral" | "accent" {
  if (score >= 85) {
    return "good";
  }
  if (score >= 65) {
    return "accent";
  }
  if (score >= 40) {
    return "warn";
  }
  return "warn";
}

function statusTone(tone: string): "good" | "warn" | "neutral" | "accent" {
  if (tone === "good" || tone === "warn" || tone === "neutral" || tone === "accent") {
    return tone;
  }
  return "neutral";
}

function pantryStatusLabel(status: string) {
  return status.replace(/_/g, " ");
}

function formatExpiringDays(days: number) {
  if (days < 0) {
    return "expired";
  }
  if (days === 0) {
    return "expires today";
  }
  if (days === 1) {
    return "1 day";
  }
  return `${days} days`;
}

function formatPantryQuantity(value?: number | null, unit?: string | null) {
  const quantity = value ?? 0;
  return `${quantity} ${unit || "units"}`;
}

function groupPantryItems(items: PantryItem[]) {
  const groups = new Map<string, PantryItem[]>();
  items.forEach((item) => {
    const location = normalizedLocation(item.storage_location);
    groups.set(location, [...(groups.get(location) ?? []), item]);
  });
  return Array.from(groups.entries())
    .sort(([left], [right]) => locationRank(left) - locationRank(right) || left.localeCompare(right))
    .map(([location, groupItems]) => ({
      location,
      label: labelLocation(location),
      items: [...groupItems].sort(sortPantryItems)
    }));
}

function sortPantryItems(left: PantryItem, right: PantryItem) {
  return pantryPriority(left) - pantryPriority(right) || left.name.localeCompare(right.name);
}

function pantryPriority(item: PantryItem) {
  if (item.status !== "active") {
    return 4;
  }
  if (item.is_low_stock) {
    return 0;
  }
  if (item.expires_on && daysUntil(item.expires_on) <= 7) {
    return 1;
  }
  return 2;
}

function normalizedLocation(location?: string | null) {
  return location?.trim().toLowerCase() || "no_location";
}

function labelLocation(location: string) {
  if (location === "no_location") {
    return "No location";
  }
  return location.replace(/_/g, " ").replace(/\b\w/g, (letter) => letter.toUpperCase());
}

function locationRank(location: string) {
  const order = ["fridge", "freezer", "pantry", "counter", "no_location"];
  const index = order.indexOf(location);
  return index === -1 ? order.length : index;
}

function pantryExpiryLabel(item: PantryItem) {
  if (!item.expires_on) {
    return "";
  }
  const days = daysUntil(item.expires_on);
  if (days < 0) {
    return "expired";
  }
  if (days === 0) {
    return "expires today";
  }
  if (days <= 7) {
    return `${days}d expiry`;
  }
  return "";
}

function pantryExpiryTone(item: PantryItem): "good" | "warn" | "neutral" | "accent" {
  if (!item.expires_on) {
    return "neutral";
  }
  return daysUntil(item.expires_on) <= 7 ? "warn" : "good";
}

function daysUntil(date: string) {
  const today = new Date();
  const target = new Date(`${date}T12:00:00`);
  today.setHours(12, 0, 0, 0);
  return Math.ceil((target.getTime() - today.getTime()) / 86_400_000);
}
