import {
  Activity,
  BookOpen,
  Brain,
  Camera,
  Gauge,
  Home,
  LogOut,
  Plus,
  RefreshCw,
  ScanBarcode,
  Settings,
  Shield,
  Target,
  Trophy,
  Users,
  Utensils
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import type { CSSProperties, FormEvent, ReactNode } from "react";
import { api, ApiError } from "./services/api";
import type {
  AdminSettings,
  AiStatus,
  DailyHealthResponse,
  DailyMealsResponse,
  FederationStatus,
  Food,
  FoodDraftPayload,
  FoodEntryDraft,
  Goal,
  Household,
  HouseholdAnalytics,
  HouseholdChallenge,
  HouseholdRecipe,
  HouseholdSharedMeal,
  HealthProvider,
  User
} from "./types";

type Screen = "today" | "log" | "goals" | "health" | "scan" | "household" | "admin";
type AuthMode = "register" | "login";

const emptyDaily: DailyMealsResponse = {
  date: new Date().toISOString().slice(0, 10),
  totals: { calories: 0, protein_g: 0, carbs_g: 0, fat_g: 0, fiber_g: 0 },
  meals: []
};

const defaultGoal: Goal = {
  id: "",
  target_calories: 2200,
  protein_g: 150,
  carbs_g: 220,
  fat_g: 70,
  fiber_g: 30,
  step_goal: 8000,
  goal_type: "maintenance",
  updated_at: ""
};

const emptyHealth: DailyHealthResponse = {
  date: new Date().toISOString().slice(0, 10),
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

const defaultDraftFood: FoodDraftPayload = {
  barcode: null,
  name: "",
  brand: null,
  serving_size_amount: 1,
  serving_size_unit: "serving",
  calories_per_serving: 0,
  protein_g: 0,
  carbs_g: 0,
  fat_g: 0,
  fiber_g: 0,
  sugar_g: 0,
  sodium_mg: 0
};

const tokenKey = "pantrypulse.token";
const todayIso = () => new Date().toISOString().slice(0, 10);

export default function App() {
  const [token, setToken] = useState(() => localStorage.getItem(tokenKey) ?? "");
  const [user, setUser] = useState<User | null>(null);
  const [screen, setScreen] = useState<Screen>("today");
  const [daily, setDaily] = useState<DailyMealsResponse>(emptyDaily);
  const [goal, setGoal] = useState<Goal>(defaultGoal);
  const [foods, setFoods] = useState<Food[]>([]);
  const [healthDaily, setHealthDaily] = useState<DailyHealthResponse>(emptyHealth);
  const [healthProviders, setHealthProviders] = useState<HealthProvider[]>([]);
  const [drafts, setDrafts] = useState<FoodEntryDraft[]>([]);
  const [aiStatus, setAiStatus] = useState<AiStatus | null>(null);
  const [households, setHouseholds] = useState<Household[]>([]);
  const [federation, setFederation] = useState<FederationStatus | null>(null);
  const [adminSettings, setAdminSettings] = useState<AdminSettings | null>(null);
  const [serverStatus, setServerStatus] = useState<"checking" | "online" | "offline">("checking");
  const [notice, setNotice] = useState("");
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    api
      .live()
      .then(() => setServerStatus("online"))
      .catch(() => setServerStatus("offline"));
    api.federationStatus().then(setFederation).catch(() => undefined);
  }, []);

  useEffect(() => {
    if (!token) {
      setUser(null);
      return;
    }

    api
      .me(token)
      .then((profile) => {
        setUser(profile);
        localStorage.setItem(tokenKey, token);
      })
      .catch(() => {
        localStorage.removeItem(tokenKey);
        setToken("");
        setUser(null);
      });
  }, [token]);

  useEffect(() => {
    if (!token || !user) {
      return;
    }
    refreshAppData();
  }, [token, user?.id]);

  const macroPercents = useMemo(
    () => ({
      calories: percent(daily.totals.calories, goal.target_calories),
      protein: percent(daily.totals.protein_g, goal.protein_g),
      carbs: percent(daily.totals.carbs_g, goal.carbs_g),
      fat: percent(daily.totals.fat_g, goal.fat_g)
    }),
    [daily, goal]
  );

  async function refreshAppData() {
    if (!token) {
      return;
    }
    setLoading(true);
    try {
      const [dailyMeals, currentGoal, foodList] = await Promise.all([
        api.dailyMeals(token),
        api.getGoal(token),
        api.listFoods(token)
      ]);
      setDaily(dailyMeals);
      setGoal(currentGoal);
      setFoods(foodList);
      const [healthSummary, providerList, draftList, currentAiStatus, householdList] = await Promise.all([
        api.dailyHealth(token),
        api.healthProviders(token),
        api.ocrDrafts(token),
        api.aiStatus(token),
        api.households(token)
      ]);
      setHealthDaily(healthSummary);
      setHealthProviders(providerList);
      setDrafts(draftList);
      setAiStatus(currentAiStatus);
      setHouseholds(householdList);

      if (user?.role === "admin") {
        api.adminSettings(token).then(setAdminSettings).catch(() => undefined);
      }
    } catch (error) {
      setNotice(messageFor(error));
    } finally {
      setLoading(false);
    }
  }

  function handleAuth(authToken: string, profile: User) {
    localStorage.setItem(tokenKey, authToken);
    setToken(authToken);
    setUser(profile);
    setNotice("");
  }

  function signOut() {
    localStorage.removeItem(tokenKey);
    setToken("");
    setUser(null);
    setDaily(emptyDaily);
    setHealthDaily(emptyHealth);
    setHealthProviders([]);
    setDrafts([]);
    setAiStatus(null);
    setHouseholds([]);
    setFoods([]);
    setAdminSettings(null);
  }

  if (!user) {
    return (
      <AuthScreen
        serverStatus={serverStatus}
        federation={federation}
        onAuth={handleAuth}
        notice={notice}
        setNotice={setNotice}
      />
    );
  }

  return (
    <div className="app-shell">
      <header className="topbar">
        <div>
          <p className="eyebrow">PantryPulse</p>
          <h1>Today</h1>
        </div>
        <div className="topbar-actions">
          <StatusPill label={serverStatus} tone={serverStatus === "online" ? "good" : "warn"} />
          <button className="icon-button" onClick={refreshAppData} aria-label="Refresh data">
            <RefreshCw size={18} />
          </button>
          <button className="icon-button" onClick={signOut} aria-label="Sign out">
            <LogOut size={18} />
          </button>
        </div>
      </header>

      <main>
        <section className="privacy-strip">
          <StatusPill label="local-only default" tone="good" icon={<Shield size={14} />} />
          <StatusPill
            label={federation?.enabled ? "federation on" : "federation off"}
            tone={federation?.enabled ? "warn" : "neutral"}
          />
          <StatusPill label={user.role} tone={user.role === "admin" ? "accent" : "neutral"} />
        </section>

        {notice ? <p className="notice">{notice}</p> : null}

        {screen === "today" ? (
          <TodayView
            daily={daily}
            goal={goal}
            macroPercents={macroPercents}
            onDeleteMeal={async (mealId) => {
              await api.deleteMeal(token, mealId);
              await refreshAppData();
            }}
          />
        ) : null}

        {screen === "log" ? (
          <LogView
            foods={foods}
            token={token}
            onLogged={async () => {
              setNotice("Meal logged.");
              await refreshAppData();
              setScreen("today");
            }}
            onError={(error) => setNotice(messageFor(error))}
          />
        ) : null}

        {screen === "goals" ? (
          <GoalsView
            goal={goal}
            token={token}
            onSaved={(nextGoal) => {
              setGoal(nextGoal);
              setNotice("Goals updated.");
            }}
            onError={(error) => setNotice(messageFor(error))}
          />
        ) : null}

        {screen === "health" ? (
          <HealthView
            token={token}
            healthDaily={healthDaily}
            providers={healthProviders}
            onChanged={async (message) => {
              setNotice(message);
              await refreshAppData();
            }}
            onError={(error) => setNotice(messageFor(error))}
          />
        ) : null}

        {screen === "scan" ? (
          <ReviewView
            token={token}
            drafts={drafts}
            aiStatus={aiStatus}
            households={households}
            onChanged={async (message) => {
              setNotice(message);
              await refreshAppData();
            }}
            onError={(error) => setNotice(messageFor(error))}
          />
        ) : null}

        {screen === "household" ? (
          <HouseholdView
            token={token}
            households={households}
            onChanged={async (message) => {
              setNotice(message);
              await refreshAppData();
            }}
            onError={(error) => setNotice(messageFor(error))}
          />
        ) : null}

        {screen === "admin" ? (
          <AdminView
            user={user}
            adminSettings={adminSettings}
            federation={federation}
          />
        ) : null}
      </main>

      <nav className="bottom-nav" aria-label="Main">
        <NavButton active={screen === "today"} icon={<Gauge size={20} />} label="Today" onClick={() => setScreen("today")} />
        <NavButton active={screen === "log"} icon={<Plus size={20} />} label="Log" onClick={() => setScreen("log")} />
        <NavButton active={screen === "goals"} icon={<Target size={20} />} label="Goals" onClick={() => setScreen("goals")} />
        <NavButton active={screen === "health"} icon={<Activity size={20} />} label="Health" onClick={() => setScreen("health")} />
        <NavButton active={screen === "scan"} icon={<Camera size={20} />} label="Scan" onClick={() => setScreen("scan")} />
        <NavButton active={screen === "household"} icon={<Users size={20} />} label="House" onClick={() => setScreen("household")} />
        <NavButton active={screen === "admin"} icon={<Settings size={20} />} label="Admin" onClick={() => setScreen("admin")} />
      </nav>

      {loading ? <div className="loading-bar" /> : null}
    </div>
  );
}

function AuthScreen({
  serverStatus,
  federation,
  onAuth,
  notice,
  setNotice
}: {
  serverStatus: string;
  federation: FederationStatus | null;
  onAuth: (token: string, user: User) => void;
  notice: string;
  setNotice: (notice: string) => void;
}) {
  const [mode, setMode] = useState<AuthMode>("register");
  const [email, setEmail] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setNotice("");
    try {
      const response =
        mode === "register"
          ? await api.register({ email, display_name: displayName, password })
          : await api.login({ email, password });
      onAuth(response.token, response.user);
    } catch (error) {
      setNotice(messageFor(error));
    } finally {
      setBusy(false);
    }
  }

  return (
    <main className="auth-layout">
      <section className="auth-panel">
        <div className="brand-row">
          <div className="brand-mark">
            <Utensils size={24} />
          </div>
          <div>
            <p className="eyebrow">PantryPulse</p>
            <h1>Private food logging</h1>
          </div>
        </div>

        <div className="privacy-strip">
          <StatusPill label={serverStatus} tone={serverStatus === "online" ? "good" : "warn"} />
          <StatusPill label={federation?.enabled ? "federation on" : "federation off"} tone="neutral" />
        </div>

        <div className="segmented">
          <button className={mode === "register" ? "active" : ""} onClick={() => setMode("register")} type="button">
            First user
          </button>
          <button className={mode === "login" ? "active" : ""} onClick={() => setMode("login")} type="button">
            Log in
          </button>
        </div>

        <form onSubmit={submit} className="form-grid">
          <label>
            Email
            <input value={email} onChange={(event) => setEmail(event.target.value)} type="email" autoComplete="email" required />
          </label>
          {mode === "register" ? (
            <label>
              Display name
              <input value={displayName} onChange={(event) => setDisplayName(event.target.value)} autoComplete="name" required />
            </label>
          ) : null}
          <label>
            Password
            <input value={password} onChange={(event) => setPassword(event.target.value)} type="password" autoComplete={mode === "register" ? "new-password" : "current-password"} required />
          </label>
          {notice ? <p className="notice">{notice}</p> : null}
          <button className="primary-button" disabled={busy} type="submit">
            <Shield size={18} />
            {mode === "register" ? "Create local admin" : "Log in"}
          </button>
        </form>
      </section>
    </main>
  );
}

function TodayView({
  daily,
  goal,
  macroPercents,
  onDeleteMeal
}: {
  daily: DailyMealsResponse;
  goal: Goal;
  macroPercents: Record<string, number>;
  onDeleteMeal: (mealId: string) => Promise<void>;
}) {
  return (
    <section className="view-stack">
      <div className="macro-grid">
        <MacroRing label="Calories" value={daily.totals.calories} target={goal.target_calories} percent={macroPercents.calories} unit="kcal" />
        <MacroRing label="Protein" value={daily.totals.protein_g} target={goal.protein_g} percent={macroPercents.protein} unit="g" />
        <MacroRing label="Carbs" value={daily.totals.carbs_g} target={goal.carbs_g} percent={macroPercents.carbs} unit="g" />
        <MacroRing label="Fat" value={daily.totals.fat_g} target={goal.fat_g} percent={macroPercents.fat} unit="g" />
      </div>

      <section className="panel">
        <div className="section-heading">
          <h2>Logged meals</h2>
          <span>{daily.date}</span>
        </div>
        <div className="meal-list">
          {daily.meals.length === 0 ? (
            <p className="empty-state">No meals logged today.</p>
          ) : (
            daily.meals.map((meal) => (
              <article className="meal-row" key={meal.id}>
                <div>
                  <strong>{meal.food_name_snapshot}</strong>
                  <span>{meal.meal_type} · {formatTime(meal.logged_at)}</span>
                </div>
                <div className="meal-macros">
                  <strong>{round(meal.calories)} kcal</strong>
                  <span>{round(meal.protein_g)}p / {round(meal.carbs_g)}c / {round(meal.fat_g)}f</span>
                </div>
                <button className="text-button" onClick={() => onDeleteMeal(meal.id)} type="button">
                  Remove
                </button>
              </article>
            ))
          )}
        </div>
      </section>
    </section>
  );
}

function LogView({
  foods,
  token,
  onLogged,
  onError
}: {
  foods: Food[];
  token: string;
  onLogged: () => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [selectedFoodId, setSelectedFoodId] = useState("");
  const [mealType, setMealType] = useState("breakfast");
  const [servings, setServings] = useState(1);
  const [name, setName] = useState("");
  const [barcode, setBarcode] = useState("");
  const [calories, setCalories] = useState(350);
  const [protein, setProtein] = useState(25);
  const [carbs, setCarbs] = useState(35);
  const [fat, setFat] = useState(12);
  const [busy, setBusy] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    try {
      const foodId = selectedFoodId || (await api.createFood(token, {
        barcode: barcode || null,
        name,
        brand: null,
        serving_size_amount: 1,
        serving_size_unit: "serving",
        calories_per_serving: Number(calories),
        protein_g: Number(protein),
        carbs_g: Number(carbs),
        fat_g: Number(fat),
        fiber_g: 0,
        sugar_g: 0,
        sodium_mg: 0
      })).id;

      await api.createMealLog(token, {
        food_id: foodId,
        meal_type: mealType,
        serving_multiplier: Number(servings)
      });
      await onLogged();
      setName("");
      setBarcode("");
      setSelectedFoodId("");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="panel">
      <div className="section-heading">
        <h2>Fast log</h2>
        <ScanBarcode size={20} />
      </div>

      <form className="form-grid" onSubmit={submit}>
        <label>
          Recent food
          <select value={selectedFoodId} onChange={(event) => setSelectedFoodId(event.target.value)}>
            <option value="">Quick-add new food</option>
            {foods.map((food) => (
              <option key={food.id} value={food.id}>
                {food.name}
              </option>
            ))}
          </select>
        </label>

        {!selectedFoodId ? (
          <>
            <label>
              Food name
              <input value={name} onChange={(event) => setName(event.target.value)} required />
            </label>
            <label>
              Barcode
              <input value={barcode} onChange={(event) => setBarcode(event.target.value)} inputMode="numeric" />
            </label>
            <div className="number-grid">
              <label>
                kcal
                <input value={calories} onChange={(event) => setCalories(Number(event.target.value))} type="number" min="0" />
              </label>
              <label>
                Protein
                <input value={protein} onChange={(event) => setProtein(Number(event.target.value))} type="number" min="0" />
              </label>
              <label>
                Carbs
                <input value={carbs} onChange={(event) => setCarbs(Number(event.target.value))} type="number" min="0" />
              </label>
              <label>
                Fat
                <input value={fat} onChange={(event) => setFat(Number(event.target.value))} type="number" min="0" />
              </label>
            </div>
          </>
        ) : null}

        <div className="number-grid">
          <label>
            Meal
            <select value={mealType} onChange={(event) => setMealType(event.target.value)}>
              <option value="breakfast">Breakfast</option>
              <option value="lunch">Lunch</option>
              <option value="dinner">Dinner</option>
              <option value="snack">Snack</option>
            </select>
          </label>
          <label>
            Servings
            <input value={servings} onChange={(event) => setServings(Number(event.target.value))} type="number" min="0.1" step="0.1" />
          </label>
        </div>

        <button className="primary-button" disabled={busy} type="submit">
          <Plus size={18} />
          Log meal
        </button>
      </form>
    </section>
  );
}

function GoalsView({
  goal,
  token,
  onSaved,
  onError
}: {
  goal: Goal;
  token: string;
  onSaved: (goal: Goal) => void;
  onError: (error: unknown) => void;
}) {
  const [draft, setDraft] = useState(goal);

  useEffect(() => setDraft(goal), [goal]);

  async function submit(event: FormEvent) {
    event.preventDefault();
    try {
      const nextGoal = await api.updateGoal(token, {
        target_calories: Number(draft.target_calories),
        protein_g: Number(draft.protein_g),
        carbs_g: Number(draft.carbs_g),
        fat_g: Number(draft.fat_g),
        fiber_g: Number(draft.fiber_g),
        step_goal: Number(draft.step_goal),
        goal_type: draft.goal_type
      });
      onSaved(nextGoal);
    } catch (error) {
      onError(error);
    }
  }

  return (
    <section className="panel">
      <div className="section-heading">
        <h2>Targets</h2>
        <Target size={20} />
      </div>
      <form className="form-grid" onSubmit={submit}>
        <label>
          Goal type
          <select value={draft.goal_type} onChange={(event) => setDraft({ ...draft, goal_type: event.target.value })}>
            <option value="maintenance">Maintenance</option>
            <option value="weight_loss">Weight loss</option>
            <option value="weight_gain">Weight gain</option>
            <option value="muscle_gain">Muscle gain</option>
          </select>
        </label>
        <div className="number-grid">
          <NumberField label="Calories" value={draft.target_calories} onChange={(value) => setDraft({ ...draft, target_calories: value })} />
          <NumberField label="Protein" value={draft.protein_g} onChange={(value) => setDraft({ ...draft, protein_g: value })} />
          <NumberField label="Carbs" value={draft.carbs_g} onChange={(value) => setDraft({ ...draft, carbs_g: value })} />
          <NumberField label="Fat" value={draft.fat_g} onChange={(value) => setDraft({ ...draft, fat_g: value })} />
          <NumberField label="Fiber" value={draft.fiber_g} onChange={(value) => setDraft({ ...draft, fiber_g: value })} />
          <NumberField label="Steps" value={draft.step_goal} onChange={(value) => setDraft({ ...draft, step_goal: value })} />
        </div>
        <button className="primary-button" type="submit">
          <Target size={18} />
          Save targets
        </button>
      </form>
    </section>
  );
}

function HealthView({
  token,
  healthDaily,
  providers,
  onChanged,
  onError
}: {
  token: string;
  healthDaily: DailyHealthResponse;
  providers: HealthProvider[];
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [kind, setKind] = useState("steps");
  const [value, setValue] = useState(8000);
  const [unit, setUnit] = useState("count");
  const [providerId, setProviderId] = useState("manual");
  const [busy, setBusy] = useState(false);

  async function syncMock() {
    setBusy(true);
    try {
      const result = await api.syncHealthProvider(token, "mock");
      await onChanged(`Mock sync added ${result.inserted} samples.`);
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    try {
      await api.createHealthSample(token, {
        provider_id: providerId,
        kind,
        value: Number(value),
        unit
      });
      await onChanged("Health sample saved.");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="view-stack">
      <div className="macro-grid">
        <MetricCard label="Steps" value={healthDaily.totals.steps} unit="steps" />
        <MetricCard label="Burned" value={healthDaily.totals.calories_burned} unit="kcal" />
        <MetricCard label="Workout" value={healthDaily.totals.workout_minutes} unit="min" />
        <MetricCard label="Sleep" value={healthDaily.totals.sleep_minutes} unit="min" />
      </div>

      <section className="panel">
        <div className="section-heading">
          <h2>Providers</h2>
          <button className="text-button inline" disabled={busy} onClick={syncMock} type="button">
            Sync mock
          </button>
        </div>
        <div className="provider-grid">
          {providers.map((provider) => (
            <article className="provider-row" key={provider.id}>
              <div>
                <strong>{provider.display_name}</strong>
                <span>{provider.connection_mode.replace(/_/g, " ")} · {provider.status}</span>
              </div>
              <StatusPill
                label={provider.enabled ? (provider.supports_sync ? "sync" : "bridge") : "off"}
                tone={provider.enabled ? "good" : "neutral"}
              />
            </article>
          ))}
        </div>
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Add sample</h2>
          <Activity size={20} />
        </div>
        <form className="form-grid" onSubmit={submit}>
          <div className="number-grid">
            <label>
              Kind
              <select value={kind} onChange={(event) => {
                const nextKind = event.target.value;
                setKind(nextKind);
                setUnit(defaultUnitForKind(nextKind));
              }}>
                <option value="steps">Steps</option>
                <option value="calories_burned">Calories burned</option>
                <option value="workout_minutes">Workout minutes</option>
                <option value="sleep_minutes">Sleep minutes</option>
                <option value="weight">Weight</option>
                <option value="body_fat_percent">Body fat</option>
              </select>
            </label>
            <label>
              Provider
              <select value={providerId} onChange={(event) => setProviderId(event.target.value)}>
                <option value="manual">Manual</option>
                {providers.map((provider) => (
                  <option key={provider.id} value={provider.id}>
                    {provider.display_name}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Value
              <input value={value} onChange={(event) => setValue(Number(event.target.value))} type="number" min="0" step="0.1" />
            </label>
            <label>
              Unit
              <input value={unit} onChange={(event) => setUnit(event.target.value)} />
            </label>
          </div>
          <button className="primary-button" disabled={busy} type="submit">
            <Plus size={18} />
            Save sample
          </button>
        </form>
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Samples</h2>
          <span>{healthDaily.date}</span>
        </div>
        <div className="meal-list">
          {healthDaily.samples.length === 0 ? (
            <p className="empty-state">No health samples for today.</p>
          ) : (
            healthDaily.samples.map((sample) => (
              <article className="meal-row" key={sample.id}>
                <div>
                  <strong>{sample.kind.replace(/_/g, " ")}</strong>
                  <span>{sample.provider_id} · {formatTime(sample.recorded_at)}</span>
                </div>
                <div className="meal-macros">
                  <strong>{round(sample.value)} {sample.unit}</strong>
                </div>
              </article>
            ))
          )}
        </div>
      </section>
    </section>
  );
}

function ReviewView({
  token,
  drafts,
  aiStatus,
  households,
  onChanged,
  onError
}: {
  token: string;
  drafts: FoodEntryDraft[];
  aiStatus: AiStatus | null;
  households: Household[];
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [rawText, setRawText] = useState("");
  const [aiText, setAiText] = useState("");
  const [selectedDraft, setSelectedDraft] = useState<FoodEntryDraft | null>(null);
  const [draftFood, setDraftFood] = useState<FoodDraftPayload>(defaultDraftFood);
  const [visibility, setVisibility] = useState("local");
  const [householdId, setHouseholdId] = useState("");
  const [householdName, setHouseholdName] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!selectedDraft && drafts.length > 0) {
      setSelectedDraft(drafts[0]);
      setDraftFood(drafts[0].parsed_food);
    }
  }, [drafts, selectedDraft]);

  async function createOcrDraft(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    try {
      const draft = await api.createOcrDraft(token, { raw_text: rawText });
      setSelectedDraft(draft);
      setDraftFood(draft.parsed_food);
      await onChanged("OCR draft created.");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function createAiDraft(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    try {
      const draft = await api.createAiDraft(token, { input_text: aiText });
      setSelectedDraft(draft);
      setDraftFood(draft.parsed_food);
      await onChanged("AI draft created.");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function confirmDraft() {
    if (!selectedDraft) {
      return;
    }
    setBusy(true);
    try {
      await api.confirmDraft(token, selectedDraft.id, {
        food: draftFood,
        visibility,
        household_id: visibility === "household" ? householdId : null
      });
      setSelectedDraft(null);
      setDraftFood(defaultDraftFood);
      await onChanged("Draft confirmed and food saved.");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function createHousehold(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    try {
      const household = await api.createHousehold(token, { name: householdName });
      setHouseholdId(household.id);
      setVisibility("household");
      setHouseholdName("");
      await onChanged("Household created.");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  function pickDraft(draft: FoodEntryDraft) {
    setSelectedDraft(draft);
    setDraftFood(draft.parsed_food);
  }

  return (
    <section className="view-stack">
      <section className="panel">
        <div className="section-heading">
          <h2>Nutrition scan</h2>
          <Camera size={20} />
        </div>
        <form className="form-grid" onSubmit={createOcrDraft}>
          <label>
            OCR text
            <textarea value={rawText} onChange={(event) => setRawText(event.target.value)} rows={6} required />
          </label>
          <button className="primary-button" disabled={busy} type="submit">
            <Camera size={18} />
            Parse label
          </button>
        </form>
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>AI draft</h2>
          <StatusPill
            label={aiStatus?.enabled ? aiStatus.provider_mode : "disabled"}
            tone={aiStatus?.enabled ? "accent" : "neutral"}
            icon={<Brain size={14} />}
          />
        </div>
        <form className="form-grid" onSubmit={createAiDraft}>
          <label>
            Meal text
            <textarea value={aiText} onChange={(event) => setAiText(event.target.value)} rows={4} disabled={!aiStatus?.enabled} />
          </label>
          <button className="primary-button" disabled={busy || !aiStatus?.enabled} type="submit">
            <Brain size={18} />
            Create draft
          </button>
        </form>
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Drafts</h2>
          <span>{drafts.length}</span>
        </div>
        <div className="draft-list">
          {drafts.length === 0 ? (
            <p className="empty-state">No drafts pending review.</p>
          ) : (
            drafts.map((draft) => (
              <button
                className={selectedDraft?.id === draft.id ? "draft-chip active" : "draft-chip"}
                key={draft.id}
                onClick={() => pickDraft(draft)}
                type="button"
              >
                <strong>{draft.parsed_food.name}</strong>
                <span>{draft.source} · {draft.status}</span>
              </button>
            ))
          )}
        </div>
      </section>

      {selectedDraft ? (
        <section className="panel">
          <div className="section-heading">
            <h2>Review</h2>
            <StatusPill label={selectedDraft.status} tone={selectedDraft.status === "pending" ? "warn" : "good"} />
          </div>
          <DraftFoodFields value={draftFood} onChange={setDraftFood} />
          {selectedDraft.warnings.length > 0 ? (
            <ul className="plain-list compact-list">
              {selectedDraft.warnings.map((warning) => (
                <li key={warning}>{warning}</li>
              ))}
            </ul>
          ) : null}
          <div className="number-grid review-actions">
            <label>
              Visibility
              <select value={visibility} onChange={(event) => setVisibility(event.target.value)}>
                <option value="local">Local</option>
                <option value="household">Household</option>
              </select>
            </label>
            <label>
              Household
              <select value={householdId} onChange={(event) => setHouseholdId(event.target.value)} disabled={visibility !== "household"}>
                <option value="">Select</option>
                {households.map((household) => (
                  <option key={household.id} value={household.id}>
                    {household.name}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <button className="primary-button" disabled={busy || selectedDraft.status !== "pending"} onClick={confirmDraft} type="button">
            <Plus size={18} />
            Save reviewed food
          </button>
        </section>
      ) : null}

      <section className="panel">
        <div className="section-heading">
          <h2>Households</h2>
          <Home size={20} />
        </div>
        <form className="form-grid" onSubmit={createHousehold}>
          <label>
            Name
            <input value={householdName} onChange={(event) => setHouseholdName(event.target.value)} required />
          </label>
          <button className="primary-button" disabled={busy} type="submit">
            <Home size={18} />
            Create household
          </button>
        </form>
      </section>
    </section>
  );
}

function HouseholdView({
  token,
  households,
  onChanged,
  onError
}: {
  token: string;
  households: Household[];
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [selectedHouseholdId, setSelectedHouseholdId] = useState("");
  const [date, setDate] = useState(todayIso());
  const [analytics, setAnalytics] = useState<HouseholdAnalytics | null>(null);
  const [sharedMeals, setSharedMeals] = useState<HouseholdSharedMeal[]>([]);
  const [recipes, setRecipes] = useState<HouseholdRecipe[]>([]);
  const [challenges, setChallenges] = useState<HouseholdChallenge[]>([]);
  const [householdName, setHouseholdName] = useState("");
  const [mealDraft, setMealDraft] = useState({
    name: "Family dinner",
    meal_type: "dinner",
    servings: 2,
    calories_per_serving: 550,
    protein_g: 35,
    carbs_g: 50,
    fat_g: 18,
    fiber_g: 8,
    notes: ""
  });
  const [recipeDraft, setRecipeDraft] = useState({
    name: "Weeknight bowl",
    description: "",
    servings: 4,
    calories_per_serving: 520,
    protein_g: 32,
    carbs_g: 58,
    fat_g: 16,
    fiber_g: 9
  });
  const [ingredientsText, setIngredientsText] = useState("Rice\nChicken\nVegetables");
  const [instructionsText, setInstructionsText] = useState("Cook base\nAssemble bowls");
  const [challengeDraft, setChallengeDraft] = useState({
    name: "Weekly steps",
    description: "",
    metric: "steps",
    target_value: 50000,
    start_date: todayIso(),
    end_date: todayIso()
  });
  const [checkinChallengeId, setCheckinChallengeId] = useState("");
  const [checkinValue, setCheckinValue] = useState(8000);
  const [checkinNote, setCheckinNote] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!selectedHouseholdId && households.length > 0) {
      setSelectedHouseholdId(households[0].id);
    }
  }, [households, selectedHouseholdId]);

  useEffect(() => {
    if (!selectedHouseholdId) {
      setAnalytics(null);
      setSharedMeals([]);
      setRecipes([]);
      setChallenges([]);
      return;
    }
    void loadHouseholdData(selectedHouseholdId, date);
  }, [selectedHouseholdId, date]);

  useEffect(() => {
    if (challenges.length === 0) {
      setCheckinChallengeId("");
      return;
    }
    if (!challenges.some((challenge) => challenge.id === checkinChallengeId)) {
      setCheckinChallengeId(challenges[0].id);
    }
  }, [challenges, checkinChallengeId]);

  async function loadHouseholdData(householdId = selectedHouseholdId, targetDate = date) {
    if (!householdId) {
      return;
    }
    setBusy(true);
    try {
      const [nextAnalytics, nextMeals, nextRecipes, nextChallenges] = await Promise.all([
        api.householdAnalytics(token, householdId, targetDate),
        api.householdSharedMeals(token, householdId, targetDate),
        api.householdRecipes(token, householdId),
        api.householdChallenges(token, householdId)
      ]);
      setAnalytics(nextAnalytics);
      setSharedMeals(nextMeals);
      setRecipes(nextRecipes);
      setChallenges(nextChallenges);
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function createHousehold(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    try {
      const household = await api.createHousehold(token, { name: householdName });
      setSelectedHouseholdId(household.id);
      setHouseholdName("");
      await onChanged("Household created.");
      await loadHouseholdData(household.id, date);
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function createSharedMeal(event: FormEvent) {
    event.preventDefault();
    if (!selectedHouseholdId) {
      return;
    }
    setBusy(true);
    try {
      await api.createHouseholdSharedMeal(token, selectedHouseholdId, {
        ...mealDraft,
        served_at: `${date}T18:00:00.000Z`
      });
      await loadHouseholdData();
      await onChanged("Shared meal added.");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function createRecipe(event: FormEvent) {
    event.preventDefault();
    if (!selectedHouseholdId) {
      return;
    }
    setBusy(true);
    try {
      await api.createHouseholdRecipe(token, selectedHouseholdId, {
        ...recipeDraft,
        ingredients: splitLines(ingredientsText),
        instructions: splitLines(instructionsText)
      });
      await loadHouseholdData();
      await onChanged("Recipe saved.");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function createChallenge(event: FormEvent) {
    event.preventDefault();
    if (!selectedHouseholdId) {
      return;
    }
    setBusy(true);
    try {
      await api.createHouseholdChallenge(token, selectedHouseholdId, challengeDraft);
      await loadHouseholdData();
      await onChanged("Challenge created.");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function createCheckin(event: FormEvent) {
    event.preventDefault();
    if (!selectedHouseholdId || !checkinChallengeId) {
      return;
    }
    setBusy(true);
    try {
      await api.createHouseholdChallengeCheckin(token, selectedHouseholdId, checkinChallengeId, {
        checkin_date: date,
        value: Number(checkinValue),
        note: checkinNote || null
      });
      setCheckinNote("");
      await loadHouseholdData();
      await onChanged("Challenge check-in saved.");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  const selectedHousehold = households.find((household) => household.id === selectedHouseholdId);

  return (
    <section className="view-stack">
      <section className="panel">
        <div className="section-heading">
          <h2>Household</h2>
          <Users size={20} />
        </div>
        <div className="number-grid">
          <label>
            Space
            <select value={selectedHouseholdId} onChange={(event) => setSelectedHouseholdId(event.target.value)}>
              <option value="">Select</option>
              {households.map((household) => (
                <option key={household.id} value={household.id}>
                  {household.name}
                </option>
              ))}
            </select>
          </label>
          <label>
            Date
            <input value={date} onChange={(event) => setDate(event.target.value)} type="date" />
          </label>
        </div>
        <form className="form-grid household-create" onSubmit={createHousehold}>
          <label>
            New household
            <input value={householdName} onChange={(event) => setHouseholdName(event.target.value)} />
          </label>
          <button className="primary-button" disabled={busy || !householdName.trim()} type="submit">
            <Home size={18} />
            Create
          </button>
        </form>
      </section>

      {selectedHousehold ? (
        <>
          <div className="macro-grid">
            <MetricCard label="Members" value={analytics?.member_count ?? 0} unit="people" />
            <MetricCard label="Meals" value={analytics?.shared_meal_count ?? 0} unit="shared" />
            <MetricCard label="Recipes" value={analytics?.recipe_count ?? 0} unit="saved" />
            <MetricCard label="Challenges" value={analytics?.active_challenge_count ?? 0} unit="active" />
          </div>

          <section className="panel">
            <div className="section-heading">
              <h2>Shared meals</h2>
              <span>{selectedHousehold.name}</span>
            </div>
            <form className="form-grid" onSubmit={createSharedMeal}>
              <label>
                Name
                <input value={mealDraft.name} onChange={(event) => setMealDraft({ ...mealDraft, name: event.target.value })} required />
              </label>
              <div className="number-grid">
                <label>
                  Meal
                  <select value={mealDraft.meal_type} onChange={(event) => setMealDraft({ ...mealDraft, meal_type: event.target.value })}>
                    <option value="breakfast">Breakfast</option>
                    <option value="lunch">Lunch</option>
                    <option value="dinner">Dinner</option>
                    <option value="snack">Snack</option>
                  </select>
                </label>
                <NumberField label="Servings" value={mealDraft.servings} onChange={(value) => setMealDraft({ ...mealDraft, servings: value })} />
                <NumberField label="Calories" value={mealDraft.calories_per_serving} onChange={(value) => setMealDraft({ ...mealDraft, calories_per_serving: value })} />
                <NumberField label="Protein" value={mealDraft.protein_g} onChange={(value) => setMealDraft({ ...mealDraft, protein_g: value })} />
                <NumberField label="Carbs" value={mealDraft.carbs_g} onChange={(value) => setMealDraft({ ...mealDraft, carbs_g: value })} />
                <NumberField label="Fat" value={mealDraft.fat_g} onChange={(value) => setMealDraft({ ...mealDraft, fat_g: value })} />
              </div>
              <label>
                Notes
                <input value={mealDraft.notes} onChange={(event) => setMealDraft({ ...mealDraft, notes: event.target.value })} />
              </label>
              <button className="primary-button" disabled={busy} type="submit">
                <Plus size={18} />
                Add shared meal
              </button>
            </form>
            <div className="meal-list stacked-list">
              {sharedMeals.length === 0 ? (
                <p className="empty-state">No shared meals for this date.</p>
              ) : (
                sharedMeals.map((meal) => (
                  <article className="meal-row" key={meal.id}>
                    <div>
                      <strong>{meal.name}</strong>
                      <span>{meal.meal_type} · {formatTime(meal.served_at)}</span>
                    </div>
                    <div className="meal-macros">
                      <strong>{round(meal.total_calories)} kcal</strong>
                      <span>{round(meal.total_protein_g)}p / {round(meal.total_carbs_g)}c / {round(meal.total_fat_g)}f</span>
                    </div>
                  </article>
                ))
              )}
            </div>
          </section>

          <section className="panel">
            <div className="section-heading">
              <h2>Recipes</h2>
              <BookOpen size={20} />
            </div>
            <form className="form-grid" onSubmit={createRecipe}>
              <label>
                Name
                <input value={recipeDraft.name} onChange={(event) => setRecipeDraft({ ...recipeDraft, name: event.target.value })} required />
              </label>
              <div className="number-grid">
                <NumberField label="Servings" value={recipeDraft.servings} onChange={(value) => setRecipeDraft({ ...recipeDraft, servings: value })} />
                <NumberField label="Calories" value={recipeDraft.calories_per_serving} onChange={(value) => setRecipeDraft({ ...recipeDraft, calories_per_serving: value })} />
                <NumberField label="Protein" value={recipeDraft.protein_g} onChange={(value) => setRecipeDraft({ ...recipeDraft, protein_g: value })} />
                <NumberField label="Carbs" value={recipeDraft.carbs_g} onChange={(value) => setRecipeDraft({ ...recipeDraft, carbs_g: value })} />
              </div>
              <label>
                Ingredients
                <textarea value={ingredientsText} onChange={(event) => setIngredientsText(event.target.value)} rows={4} required />
              </label>
              <label>
                Steps
                <textarea value={instructionsText} onChange={(event) => setInstructionsText(event.target.value)} rows={4} />
              </label>
              <button className="primary-button" disabled={busy} type="submit">
                <BookOpen size={18} />
                Save recipe
              </button>
            </form>
            <div className="draft-list stacked-list">
              {recipes.length === 0 ? (
                <p className="empty-state">No shared recipes yet.</p>
              ) : (
                recipes.map((recipe) => (
                  <article className="draft-chip read-only" key={recipe.id}>
                    <strong>{recipe.name}</strong>
                    <span>{round(recipe.calories_per_serving)} kcal · {recipe.ingredients.length} ingredients</span>
                  </article>
                ))
              )}
            </div>
          </section>

          <section className="panel">
            <div className="section-heading">
              <h2>Challenges</h2>
              <Trophy size={20} />
            </div>
            <form className="form-grid" onSubmit={createChallenge}>
              <label>
                Name
                <input value={challengeDraft.name} onChange={(event) => setChallengeDraft({ ...challengeDraft, name: event.target.value })} required />
              </label>
              <div className="number-grid">
                <label>
                  Metric
                  <select value={challengeDraft.metric} onChange={(event) => setChallengeDraft({ ...challengeDraft, metric: event.target.value })}>
                    <option value="steps">Steps</option>
                    <option value="workout_minutes">Workout minutes</option>
                    <option value="shared_meals">Shared meals</option>
                    <option value="custom">Custom</option>
                  </select>
                </label>
                <NumberField label="Target" value={challengeDraft.target_value} onChange={(value) => setChallengeDraft({ ...challengeDraft, target_value: value })} />
                <label>
                  Starts
                  <input value={challengeDraft.start_date} onChange={(event) => setChallengeDraft({ ...challengeDraft, start_date: event.target.value })} type="date" />
                </label>
                <label>
                  Ends
                  <input value={challengeDraft.end_date} onChange={(event) => setChallengeDraft({ ...challengeDraft, end_date: event.target.value })} type="date" />
                </label>
              </div>
              <button className="primary-button" disabled={busy} type="submit">
                <Trophy size={18} />
                Create challenge
              </button>
            </form>

            <form className="form-grid household-create" onSubmit={createCheckin}>
              <label>
                Check-in
                <select value={checkinChallengeId} onChange={(event) => setCheckinChallengeId(event.target.value)}>
                  <option value="">Select</option>
                  {challenges.map((challenge) => (
                    <option key={challenge.id} value={challenge.id}>
                      {challenge.name}
                    </option>
                  ))}
                </select>
              </label>
              <NumberField label="Value" value={checkinValue} onChange={setCheckinValue} />
              <label>
                Note
                <input value={checkinNote} onChange={(event) => setCheckinNote(event.target.value)} />
              </label>
              <button className="primary-button" disabled={busy || !checkinChallengeId} type="submit">
                <Plus size={18} />
                Check in
              </button>
            </form>

            <div className="draft-list stacked-list">
              {challenges.length === 0 ? (
                <p className="empty-state">No active challenges yet.</p>
              ) : (
                challenges.map((challenge) => (
                  <article className="draft-chip read-only" key={challenge.id}>
                    <strong>{challenge.name}</strong>
                    <span>{round(challenge.total_value)} / {round(challenge.target_value)} {challenge.metric.replace(/_/g, " ")}</span>
                    <div className="mini-progress">
                      <span style={{ width: `${Math.min(percent(challenge.total_value, challenge.target_value), 100)}%` }} />
                    </div>
                  </article>
                ))
              )}
            </div>
          </section>
        </>
      ) : (
        <section className="panel">
          <p className="empty-state">No household selected.</p>
        </section>
      )}
    </section>
  );
}

function DraftFoodFields({
  value,
  onChange
}: {
  value: FoodDraftPayload;
  onChange: (value: FoodDraftPayload) => void;
}) {
  return (
    <div className="form-grid">
      <label>
        Food name
        <input value={value.name} onChange={(event) => onChange({ ...value, name: event.target.value })} />
      </label>
      <div className="number-grid">
        <label>
          Serving
          <input value={value.serving_size_amount} onChange={(event) => onChange({ ...value, serving_size_amount: Number(event.target.value) })} type="number" min="0.1" step="0.1" />
        </label>
        <label>
          Unit
          <input value={value.serving_size_unit} onChange={(event) => onChange({ ...value, serving_size_unit: event.target.value })} />
        </label>
        <NumberField label="Calories" value={value.calories_per_serving} onChange={(next) => onChange({ ...value, calories_per_serving: next })} />
        <NumberField label="Protein" value={value.protein_g} onChange={(next) => onChange({ ...value, protein_g: next })} />
        <NumberField label="Carbs" value={value.carbs_g} onChange={(next) => onChange({ ...value, carbs_g: next })} />
        <NumberField label="Fat" value={value.fat_g} onChange={(next) => onChange({ ...value, fat_g: next })} />
        <NumberField label="Fiber" value={value.fiber_g ?? 0} onChange={(next) => onChange({ ...value, fiber_g: next })} />
        <NumberField label="Sodium" value={value.sodium_mg ?? 0} onChange={(next) => onChange({ ...value, sodium_mg: next })} />
      </div>
    </div>
  );
}

function AdminView({
  user,
  adminSettings,
  federation
}: {
  user: User;
  adminSettings: AdminSettings | null;
  federation: FederationStatus | null;
}) {
  if (user.role !== "admin") {
    return (
      <section className="panel">
        <h2>Admin</h2>
        <p className="empty-state">Admin access is required.</p>
      </section>
    );
  }

  return (
    <section className="view-stack">
      <section className="panel">
        <div className="section-heading">
          <h2>Runtime settings</h2>
          <Settings size={20} />
        </div>
        <dl className="settings-list">
          <div><dt>Mode</dt><dd>{adminSettings?.app_mode ?? "local"}</dd></div>
          <div><dt>Registration</dt><dd>{adminSettings?.registration_mode ?? "first_user_then_invite"}</dd></div>
          <div><dt>Public registration</dt><dd>{String(adminSettings?.allow_public_registration ?? false)}</dd></div>
          <div><dt>Federation</dt><dd>{String(federation?.enabled ?? false)}</dd></div>
        </dl>
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Privacy guardrails</h2>
          <Shield size={20} />
        </div>
        <ul className="plain-list">
          {federation?.never_shared_automatically.map((item) => (
            <li key={item}>{item.replace(/_/g, " ")}</li>
          ))}
        </ul>
      </section>
    </section>
  );
}

function MetricCard({
  label,
  value,
  unit
}: {
  label: string;
  value: number;
  unit: string;
}) {
  return (
    <article className="macro-card metric-card">
      <Activity size={22} />
      <h2>{label}</h2>
      <p>{round(value)} {unit}</p>
    </article>
  );
}

function MacroRing({
  label,
  value,
  target,
  percent,
  unit
}: {
  label: string;
  value: number;
  target: number;
  percent: number;
  unit: string;
}) {
  return (
    <article className="macro-card">
      <div className="ring" style={{ "--progress": `${Math.min(percent, 100)}%` } as CSSProperties}>
        <span>{Math.round(percent)}%</span>
      </div>
      <h2>{label}</h2>
      <p>{round(value)} / {round(target)} {unit}</p>
    </article>
  );
}

function NavButton({
  active,
  icon,
  label,
  onClick
}: {
  active: boolean;
  icon: ReactNode;
  label: string;
  onClick: () => void;
}) {
  return (
    <button className={active ? "active" : ""} onClick={onClick} type="button">
      {icon}
      <span>{label}</span>
    </button>
  );
}

function StatusPill({
  label,
  tone,
  icon
}: {
  label: string;
  tone: "good" | "warn" | "neutral" | "accent";
  icon?: ReactNode;
}) {
  return (
    <span className={`status-pill ${tone}`}>
      {icon}
      {label}
    </span>
  );
}

function NumberField({
  label,
  value,
  onChange
}: {
  label: string;
  value: number;
  onChange: (value: number) => void;
}) {
  return (
    <label>
      {label}
      <input value={value} onChange={(event) => onChange(Number(event.target.value))} type="number" min="0" />
    </label>
  );
}

function percent(value: number, target: number) {
  if (!target) {
    return 0;
  }
  return (value / target) * 100;
}

function round(value: number) {
  return Math.round(value);
}

function formatTime(value: string) {
  return new Intl.DateTimeFormat(undefined, {
    hour: "2-digit",
    minute: "2-digit"
  }).format(new Date(value));
}

function defaultUnitForKind(kind: string) {
  switch (kind) {
    case "steps":
      return "count";
    case "calories_burned":
      return "kcal";
    case "workout_minutes":
    case "sleep_minutes":
      return "min";
    case "weight":
      return "kg";
    case "body_fat_percent":
      return "%";
    default:
      return "";
  }
}

function splitLines(value: string) {
  return value
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);
}

function messageFor(error: unknown) {
  if (error instanceof ApiError) {
    return error.message;
  }
  if (error instanceof Error) {
    return error.message;
  }
  return "Something went wrong.";
}
