import { Check, Package, Plus, ScanBarcode, ShoppingCart, Trash2 } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { StatusPill } from "../../components/ui";
import { api } from "../../services/api";
import type { Food, FoodDraftPayload, Household, ShoppingList, ShoppingListItem } from "../../types";
import { confirmAction } from "../../utils/confirm";
import { FoodBarcodePicker } from "../add/FoodBarcodePicker";

type ListDraft = {
  name: string;
  visibility: "private" | "household";
  household_id: string;
};

type ItemDraft = {
  food_id: string;
  name: string;
  quantity: number;
  quantity_unit: string;
};

const emptyListDraft: ListDraft = {
  name: "",
  visibility: "private",
  household_id: ""
};

const emptyItemDraft: ItemDraft = {
  food_id: "",
  name: "",
  quantity: 1,
  quantity_unit: ""
};

export function ShoppingListsView({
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
  const [lists, setLists] = useState<ShoppingList[]>([]);
  const [selectedId, setSelectedId] = useState("");
  const [listDraft, setListDraft] = useState<ListDraft>(emptyListDraft);
  const [itemDraft, setItemDraft] = useState<ItemDraft>(emptyItemDraft);
  const [loading, setLoading] = useState(false);
  const [scannerOpen, setScannerOpen] = useState(false);
  const [showChecked, setShowChecked] = useState(true);

  const selectedList = useMemo(
    () => lists.find((list) => list.id === selectedId) ?? lists[0],
    [lists, selectedId]
  );
  const checkedItems = selectedList?.items.filter((item) => item.checked) ?? [];
  const visibleItems = selectedList?.items.filter((item) => showChecked || !item.checked) ?? [];

  useEffect(() => {
    void loadLists();
  }, [token]);

  async function loadLists() {
    setLoading(true);
    try {
      const nextLists = await api.shoppingLists(token);
      setLists(nextLists);
      setSelectedId((current) => current || nextLists[0]?.id || "");
    } catch (error) {
      onError(error);
    } finally {
      setLoading(false);
    }
  }

  async function createList() {
    try {
      const list = await api.createShoppingList(token, {
        name: listDraft.name,
        visibility: listDraft.visibility,
        household_id: listDraft.visibility === "household" ? listDraft.household_id || null : null
      });
      setLists((current) => [list, ...current]);
      setSelectedId(list.id);
      setListDraft(emptyListDraft);
      await onChanged("Shopping list created.");
    } catch (error) {
      onError(error);
    }
  }

  async function deleteList(listId: string) {
    if (!confirmAction("Delete this shopping list and its items?")) {
      return;
    }
    try {
      await api.deleteShoppingList(token, listId);
      const nextLists = lists.filter((list) => list.id !== listId);
      setLists(nextLists);
      setSelectedId(nextLists[0]?.id || "");
      await onChanged("Shopping list removed.");
    } catch (error) {
      onError(error);
    }
  }

  async function addItem() {
    if (!selectedList) {
      return;
    }
    const selectedFood = foods.find((food) => food.id === itemDraft.food_id);
    try {
      const updated = await api.createShoppingListItem(token, selectedList.id, {
        food_id: selectedFood?.id ?? null,
        name: selectedFood?.name ?? itemDraft.name,
        quantity: itemDraft.quantity,
        quantity_unit: itemDraft.quantity_unit || selectedFood?.serving_size_unit || null,
        source: selectedFood ? "food" : "manual"
      });
      replaceList(updated);
      setItemDraft(emptyItemDraft);
      await onChanged("Shopping item added.");
    } catch (error) {
      onError(error);
    }
  }

  async function addFoodToShoppingList(food: Food) {
    if (!selectedList) {
      return;
    }
    const updated = await api.createShoppingListItem(token, selectedList.id, {
      food_id: food.id,
      name: food.name,
      quantity: 1,
      quantity_unit: food.serving_size_unit || null,
      source: "food"
    });
    replaceList(updated);
    await onChanged("Scanned shopping item added.");
  }

  async function addDraftToShoppingList(foodDraft: FoodDraftPayload) {
    const food = await api.createFood(token, foodDraft);
    await addFoodToShoppingList(food);
  }

  async function updateItem(item: ShoppingListItem, payload: Record<string, unknown>) {
    if (!selectedList) {
      return;
    }
    try {
      replaceList(await api.updateShoppingListItem(token, selectedList.id, item.id, payload));
    } catch (error) {
      onError(error);
    }
  }

  async function deleteItem(itemId: string) {
    if (!selectedList) {
      return;
    }
    if (!confirmAction("Remove this shopping item?")) {
      return;
    }
    try {
      replaceList(await api.deleteShoppingListItem(token, selectedList.id, itemId));
      await onChanged("Shopping item removed.");
    } catch (error) {
      onError(error);
    }
  }

  async function moveItemToPantry(item: ShoppingListItem) {
    if (!selectedList) {
      return;
    }
    try {
      replaceList(await api.moveShoppingListItemToPantry(token, selectedList.id, item.id, {}));
      await onChanged("Shopping item moved to pantry.");
    } catch (error) {
      onError(error);
    }
  }

  async function moveCheckedToPantry() {
    if (!selectedList) {
      return;
    }
    const movableItems = selectedList.items.filter((item) => item.checked && !item.pantry_item_id);
    if (movableItems.length === 0) {
      await onChanged("No checked items need pantry updates.");
      return;
    }
    try {
      let updatedList = selectedList;
      for (const item of movableItems) {
        updatedList = await api.moveShoppingListItemToPantry(token, updatedList.id, item.id, {});
      }
      replaceList(updatedList);
      await onChanged(`${movableItems.length} checked items moved to pantry.`);
    } catch (error) {
      onError(error);
    }
  }

  async function clearCheckedItems() {
    if (!selectedList || checkedItems.length === 0) {
      return;
    }
    if (!confirmAction(`Remove ${checkedItems.length} checked shopping items?`)) {
      return;
    }
    try {
      let updatedList = selectedList;
      for (const item of checkedItems) {
        updatedList = await api.deleteShoppingListItem(token, updatedList.id, item.id);
      }
      replaceList(updatedList);
      await onChanged("Checked shopping items cleared.");
    } catch (error) {
      onError(error);
    }
  }

  function replaceList(list: ShoppingList) {
    setLists((current) => current.map((entry) => (entry.id === list.id ? list : entry)));
    setSelectedId(list.id);
  }

  return (
    <section className="view-stack">
      <section className="panel">
        <div className="section-heading">
          <h2>Shopping Lists</h2>
          <StatusPill label={loading ? "loading" : `${lists.length} lists`} tone="neutral" icon={<ShoppingCart size={14} />} />
        </div>
        <div className="shopping-layout">
          <div className="shopping-sidebar">
            {lists.length === 0 ? (
              <p className="empty-state">No shopping lists yet.</p>
            ) : (
              lists.map((list) => (
                <button
                  className={`shopping-list-button ${selectedList?.id === list.id ? "active" : ""}`}
                  key={list.id}
                  onClick={() => setSelectedId(list.id)}
                  type="button"
                >
                  <strong>{list.name}</strong>
                  <span>{list.items.filter((item) => !item.checked).length} open · {list.visibility}</span>
                </button>
              ))
            )}
          </div>

          <div className="form-grid">
            <label>
              List name
              <input value={listDraft.name} onChange={(event) => setListDraft({ ...listDraft, name: event.target.value })} />
            </label>
            <div className="number-grid">
              <label>
                Visibility
                <select
                  value={listDraft.visibility}
                  onChange={(event) => setListDraft({ ...listDraft, visibility: event.target.value as ListDraft["visibility"] })}
                >
                  <option value="private">Private</option>
                  <option value="household">Household</option>
                </select>
              </label>
              <label>
                Household
                <select
                  value={listDraft.household_id}
                  onChange={(event) => setListDraft({ ...listDraft, household_id: event.target.value })}
                  disabled={listDraft.visibility !== "household"}
                >
                  <option value="">Select household</option>
                  {households.map((household) => (
                    <option value={household.id} key={household.id}>{household.name}</option>
                  ))}
                </select>
              </label>
            </div>
            <button className="primary-button" onClick={() => void createList()} type="button">
              <Plus size={18} />
              Create list
            </button>
          </div>
        </div>
      </section>

      {selectedList ? (
        <section className="panel">
          <div className="section-heading">
            <div>
              <h2>{selectedList.name}</h2>
              <span>{selectedList.visibility} · {selectedList.status}</span>
            </div>
            <div className="row-actions">
              <button className="secondary-button compact-button" onClick={() => setScannerOpen((open) => !open)} type="button">
                <ScanBarcode size={16} />
                Scan
              </button>
              <button
                className="secondary-button compact-button"
                disabled={checkedItems.length === 0}
                onClick={() => void moveCheckedToPantry()}
                type="button"
              >
                <Package size={15} />
                Pantry checked
              </button>
              <button
                className="secondary-button compact-button"
                disabled={checkedItems.length === 0}
                onClick={() => setShowChecked((current) => !current)}
                type="button"
              >
                {showChecked ? "Hide checked" : "Show checked"}
              </button>
              <button
                className="secondary-button compact-button"
                disabled={checkedItems.length === 0}
                onClick={() => void clearCheckedItems()}
                type="button"
              >
                Clear checked
              </button>
              <button className="icon-button danger" onClick={() => void deleteList(selectedList.id)} type="button" aria-label="Delete shopping list">
                <Trash2 size={17} />
              </button>
            </div>
          </div>

          {scannerOpen ? (
            <FoodBarcodePicker
              actionLabel="Add to list"
              token={token}
              onDraft={addDraftToShoppingList}
              onError={onError}
              onFood={addFoodToShoppingList}
            />
          ) : null}

          <div className="form-grid shopping-item-form">
            <label>
              Food
              <select
                value={itemDraft.food_id}
                onChange={(event) => {
                  const food = foods.find((entry) => entry.id === event.target.value);
                  setItemDraft({
                    ...itemDraft,
                    food_id: event.target.value,
                    name: food?.name ?? itemDraft.name,
                    quantity_unit: food?.serving_size_unit ?? itemDraft.quantity_unit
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
              <input value={itemDraft.name} onChange={(event) => setItemDraft({ ...itemDraft, name: event.target.value })} />
            </label>
            <div className="number-grid">
              <label>
                Quantity
                <input type="number" min={0} value={itemDraft.quantity} onChange={(event) => setItemDraft({ ...itemDraft, quantity: Number(event.target.value) })} />
              </label>
              <label>
                Unit
                <input value={itemDraft.quantity_unit} onChange={(event) => setItemDraft({ ...itemDraft, quantity_unit: event.target.value })} />
              </label>
            </div>
            <button className="primary-button" onClick={() => void addItem()} type="button">
              <Plus size={18} />
              Add item
            </button>
          </div>

          <div className="shopping-items">
            {selectedList.items.length === 0 ? (
              <p className="empty-state">No items on this list.</p>
            ) : visibleItems.length === 0 ? (
              <p className="empty-state">{checkedItems.length} checked items hidden.</p>
            ) : (
              visibleItems.map((item) => (
                <ShoppingListItemRow
                  item={item}
                  key={item.id}
                  onDelete={() => void deleteItem(item.id)}
                  onMoveToPantry={() => void moveItemToPantry(item)}
                  onQuickAdd={() => void updateItem(item, { quantity: (item.quantity ?? 0) + 1, quantity_unit: item.quantity_unit || null })}
                  onToggle={() => void updateItem(item, { checked: !item.checked })}
                  onUpdate={(payload) => void updateItem(item, payload)}
                />
              ))
            )}
          </div>
        </section>
      ) : null}
    </section>
  );
}

function ShoppingListItemRow({
  item,
  onDelete,
  onMoveToPantry,
  onQuickAdd,
  onToggle,
  onUpdate
}: {
  item: ShoppingListItem;
  onDelete: () => void;
  onMoveToPantry: () => void;
  onQuickAdd: () => void;
  onToggle: () => void;
  onUpdate: (payload: Record<string, unknown>) => void;
}) {
  const [quantity, setQuantity] = useState(item.quantity ?? 1);
  const [quantityUnit, setQuantityUnit] = useState(item.quantity_unit ?? "");

  useEffect(() => {
    setQuantity(item.quantity ?? 1);
    setQuantityUnit(item.quantity_unit ?? "");
  }, [item.quantity, item.quantity_unit]);

  return (
    <article className={`shopping-item ${item.checked ? "checked" : ""}`}>
      <button className={`check-button ${item.checked ? "active" : ""}`} onClick={onToggle} type="button" aria-label={`Toggle ${item.name}`}>
        <Check size={16} />
      </button>
      <div>
        <strong>{item.name}</strong>
        <span>{item.source}</span>
      </div>
      <input type="number" min={0} value={quantity} onChange={(event) => setQuantity(Number(event.target.value))} aria-label={`${item.name} quantity`} />
      <input value={quantityUnit} onChange={(event) => setQuantityUnit(event.target.value)} aria-label={`${item.name} unit`} />
      <button
        className="secondary-button compact-button"
        onClick={onQuickAdd}
        type="button"
      >
        +1
      </button>
      <button
        className="secondary-button compact-button"
        onClick={() => onUpdate({ quantity, quantity_unit: quantityUnit || null })}
        type="button"
      >
        Save
      </button>
      <button
        className="secondary-button compact-button"
        disabled={Boolean(item.pantry_item_id)}
        onClick={onMoveToPantry}
        type="button"
      >
        <Package size={15} />
        Pantry
      </button>
      <button className="icon-button danger" onClick={onDelete} type="button" aria-label={`Remove ${item.name}`}>
        <Trash2 size={17} />
      </button>
    </article>
  );
}
