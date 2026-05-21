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
import { loggedAtForDate, messageFor, percent, todayIso } from "./utils/format";

const tokenKey = "pantrypulse.token";

export default function App() {
  const [token, setToken] = useState(() => localStorage.getItem(tokenKey) ?? "");
  const [user, setUser] = useState<User | null>(null);
  const [screen, setScreen] = useState<Screen>(() => screenFromHash());
  const [diaryDate, setDiaryDate] = useState(todayIso());
  const [addLogDate, setAddLogDate] = useState(todayIso());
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

  function navigate(nextScreen: Screen) {
    if (nextScreen === "add") {
      setAddLogDate(screen === "diary" ? diaryDate : todayIso());
    }
    setScreen(nextScreen);
    const nextHash = `#/${nextScreen}`;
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
          foods={foods}
          goal={goal}
          macroPercents={macroPercents}
          onCopyMeal={async (meal) => {
            await api.copyMealLog(token, meal.id, {
              meal_type: meal.meal_type,
              logged_at: loggedAtForDate(todayIso()),
              pull_from_pantry: true
            });
            setNotice("Meal copied.");
            await refreshAppData();
          }}
          onDeleteMeal={async (mealId) => {
            await api.deleteMeal(token, mealId);
            await refreshAppData();
          }}
          onUpdateMeal={async (meal, payload) => {
            await api.updateMealLog(token, meal.id, payload);
            setNotice("Meal updated.");
            await refreshAppData();
          }}
        />
      ) : null}

      {screen === "health" ? (
        <HealthView
          token={token}
          goal={goal}
          healthDaily={healthDaily}
          isAdmin={user.is_admin}
          providers={healthProviders}
          user={user}
          onChanged={async (message) => {
            setNotice(message);
            await refreshAppData();
          }}
          onUserSaved={setUser}
          onError={(error) => setNotice(messageFor(error))}
        />
      ) : null}

      {screen === "add" ? (
        <AddSheet
          aiStatus={aiStatus}
          defaultLogDate={addLogDate}
          drafts={drafts}
          foods={foods}
          households={households}
          token={token}
          onLogged={async (loggedDate) => {
            setNotice("Meal logged.");
            await refreshAppData();
            if (loggedDate && loggedDate !== todayIso()) {
              setDiaryDate(loggedDate);
              navigate("diary");
            } else {
              navigate("today");
            }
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
          foods={foods}
          goal={goal}
          selectedDate={diaryDate}
          token={token}
          user={user}
          onSelectedDateChange={setDiaryDate}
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
          onUserSaved={setUser}
          onSignOut={signOut}
        />
      ) : null}
    </AppLayout>
  );
}
