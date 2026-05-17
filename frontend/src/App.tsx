import { useEffect, useMemo, useState } from "react";
import { emptyDaily, emptyHealth, defaultGoal } from "./features/app/defaults";
import { AddSheet } from "./features/add/AddSheet";
import { HealthView } from "./features/health/HealthView";
import { AppLayout } from "./layouts/AppLayout";
import { AuthScreen } from "./pages/AuthPage";
import { DiaryPage } from "./pages/DiaryPage";
import { SettingsPage } from "./pages/SettingsPage";
import { TodayView } from "./pages/TodayPage";
import { screenFromHash, type Screen } from "./routes/routes";
import { api } from "./services/api";
import type {
  AdminProviderStatus,
  AdminSettings,
  AiStatus,
  DailyHealthResponse,
  DailyMealsResponse,
  ExternalRecipeProvider,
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
  const [externalRecipeProviders, setExternalRecipeProviders] = useState<ExternalRecipeProvider[]>([]);
  const [drafts, setDrafts] = useState<FoodEntryDraft[]>([]);
  const [aiStatus, setAiStatus] = useState<AiStatus | null>(null);
  const [households, setHouseholds] = useState<Household[]>([]);
  const [federation, setFederation] = useState<FederationStatus | null>(null);
  const [adminSettings, setAdminSettings] = useState<AdminSettings | null>(null);
  const [adminProviderStatus, setAdminProviderStatus] = useState<AdminProviderStatus[]>([]);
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
      const [healthSummary, providerList, recipeProviderList, draftList, currentAiStatus, householdList] = await Promise.all([
        api.dailyHealth(token),
        api.healthProviders(token),
        api.externalRecipeProviders(token),
        api.ocrDrafts(token),
        api.aiStatus(token),
        api.households(token)
      ]);
      setHealthDaily(healthSummary);
      setHealthProviders(providerList);
      setExternalRecipeProviders(recipeProviderList);
      setDrafts(draftList);
      setAiStatus(currentAiStatus);
      setHouseholds(householdList);

      if (user?.is_admin) {
        api.adminSettings(token).then(setAdminSettings).catch(() => undefined);
        api.adminProviderStatus(token).then((response) => setAdminProviderStatus(response.providers)).catch(() => undefined);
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
    setExternalRecipeProviders([]);
    setDrafts([]);
    setAiStatus(null);
    setHouseholds([]);
    setFoods([]);
    setAdminSettings(null);
    setAdminProviderStatus([]);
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
      loading={loading}
      notice={notice}
      onNavigate={navigate}
      serverStatus={serverStatus}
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

      {screen === "health" ? (
        <HealthView
          token={token}
          healthDaily={healthDaily}
          isAdmin={user.is_admin}
          providers={healthProviders}
          onChanged={async (message) => {
            setNotice(message);
            await refreshAppData();
          }}
          onError={(error) => setNotice(messageFor(error))}
        />
      ) : null}

      {screen === "add" ? (
        <AddSheet
          aiStatus={aiStatus}
          drafts={drafts}
          foods={foods}
          households={households}
          token={token}
          onLogged={async () => {
            setNotice("Meal logged.");
            await refreshAppData();
            navigate("today");
          }}
          onChanged={async (message) => {
            setNotice(message);
            await refreshAppData();
          }}
          onError={(error) => setNotice(messageFor(error))}
        />
      ) : null}

      {screen === "diary" ? (
        <DiaryPage
          goal={goal}
          token={token}
          onChanged={async (message) => {
            setNotice(message);
            await refreshAppData();
          }}
          onError={(error) => setNotice(messageFor(error))}
        />
      ) : null}

      {screen === "settings" ? (
        <SettingsPage
          adminSettings={adminSettings}
          adminProviderStatus={adminProviderStatus}
          aiStatus={aiStatus}
          externalRecipeProviders={externalRecipeProviders}
          federation={federation}
          foods={foods}
          goal={goal}
          healthProviders={healthProviders}
          households={households}
          serverStatus={serverStatus}
          token={token}
          user={user}
          onChanged={async (message) => {
            setNotice(message);
            await refreshAppData();
          }}
          onError={(error) => setNotice(messageFor(error))}
          onGoalSaved={(nextGoal) => {
            setGoal(nextGoal);
            setNotice("Goals updated.");
          }}
          onRefresh={refreshAppData}
          onSignOut={signOut}
        />
      ) : null}
    </AppLayout>
  );
}
