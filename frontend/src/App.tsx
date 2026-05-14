import { useEffect, useMemo, useState } from "react";
import { emptyDaily, emptyHealth, defaultGoal } from "./features/app/defaults";
import { AppLayout } from "./layouts/AppLayout";
import {
  AdminView,
  AuthScreen,
  GoalsView,
  HealthView,
  HouseholdView,
  LogView,
  ReviewView,
  TodayView
} from "./pages/AppPages";
import { screenFromHash, type Screen } from "./routes/routes";
import { api } from "./services/api";
import type {
  AdminSettings,
  AiStatus,
  DailyHealthResponse,
  DailyMealsResponse,
  FederationStatus,
  Food,
  FoodEntryDraft,
  Goal,
  Household,
  HealthProvider,
  User
} from "./types";
import { messageFor, percent } from "./utils/format";

const tokenKey = "pantrypulse.token";

export default function App() {
  const [token, setToken] = useState(() => localStorage.getItem(tokenKey) ?? "");
  const [user, setUser] = useState<User | null>(null);
  const [screen, setScreen] = useState<Screen>(() => screenFromHash());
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
    const syncRoute = () => setScreen(screenFromHash());
    window.addEventListener("hashchange", syncRoute);
    return () => window.removeEventListener("hashchange", syncRoute);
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

  function navigate(screen: Screen) {
    setScreen(screen);
    const nextHash = `#/${screen}`;
    if (window.location.hash !== nextHash) {
      window.location.hash = nextHash;
    }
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
    <AppLayout
      activeScreen={screen}
      federation={federation}
      loading={loading}
      notice={notice}
      onNavigate={navigate}
      onRefresh={refreshAppData}
      onSignOut={signOut}
      serverStatus={serverStatus}
      user={user}
    >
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
            navigate("today");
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
    </AppLayout>
  );
}
