import { useEffect, useMemo, useState } from "react";
import { emptyDaily, emptyGuidance, emptyHealth, defaultGoal } from "./features/app/defaults";
import { AddSheet } from "./features/add/AddSheet";
import { HealthView } from "./features/health/HealthView";
import { AppLayout } from "./layouts/AppLayout";
import { AuthScreen } from "./pages/AuthPage";
import { DiaryPage } from "./pages/DiaryPage";
import { SettingsPage } from "./pages/SettingsPage";
import { TodayView } from "./pages/TodayPage";
import { screenFromHash, type Screen, type SettingsTab } from "./routes/routes";
import { api } from "./services/api";
import type {
  AdminProviderStatus,
  AdminSettings,
  AiStatus,
  DailyGuidanceResponse,
  DailyHealthResponse,
  DailyMealsResponse,
  ExternalRecipeProvider,
  FederationStatus,
  Food,
  FoodEntryDraft,
  Goal,
  Household,
  HealthProvider,
  PlannedMeal,
  RecipeLeftover,
  User
} from "./types";
import { loggedAtForDate, messageFor, percent, todayIso } from "./utils/format";

const tokenKey = "pantrypulse.token";

export default function App() {
  const [token, setToken] = useState(() => localStorage.getItem(tokenKey) ?? "");
  const [user, setUser] = useState<User | null>(null);
  const [screen, setScreen] = useState<Screen>(() => screenFromHash());
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("profile");
  const [diaryDate, setDiaryDate] = useState(todayIso());
  const [addLogDate, setAddLogDate] = useState(todayIso());
  const [daily, setDaily] = useState<DailyMealsResponse>(emptyDaily);
  const [guidance, setGuidance] = useState<DailyGuidanceResponse>(emptyGuidance);
  const [goal, setGoal] = useState<Goal>(defaultGoal);
  const [foods, setFoods] = useState<Food[]>([]);
  const [healthDaily, setHealthDaily] = useState<DailyHealthResponse>(emptyHealth);
  const [healthProviders, setHealthProviders] = useState<HealthProvider[]>([]);
  const [plannedMeals, setPlannedMeals] = useState<PlannedMeal[]>([]);
  const [leftovers, setLeftovers] = useState<RecipeLeftover[]>([]);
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
      const today = todayIso();
      const [dailyMeals, todayGuidance, currentGoal, foodList, todayPlannedMeals, leftoverList] = await Promise.all([
        api.dailyMeals(token),
        api.todayGuidance(token),
        api.getGoal(token),
        api.listFoods(token),
        api.mealPlans(token, today, today),
        api.leftovers(token)
      ]);
      setDaily(dailyMeals);
      setGuidance(todayGuidance);
      setGoal(currentGoal);
      setFoods(foodList);
      setPlannedMeals(todayPlannedMeals);
      setLeftovers(leftoverList);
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
    if (profile.must_change_password) {
      setScreen("settings");
      setSettingsTab("profile");
      if (window.location.hash !== "#/settings") {
        window.location.hash = "#/settings";
      }
      setNotice("Set a new password before continuing.");
    } else {
      setNotice("");
    }
  }

  function signOut() {
    const currentToken = token;
    if (currentToken) {
      void api.logout(currentToken).catch(() => undefined);
    }
    localStorage.removeItem(tokenKey);
    setToken("");
    setUser(null);
    setDaily(emptyDaily);
    setGuidance(emptyGuidance);
    setHealthDaily(emptyHealth);
    setHealthProviders([]);
    setPlannedMeals([]);
    setLeftovers([]);
    setExternalRecipeProviders([]);
    setDrafts([]);
    setAiStatus(null);
    setHouseholds([]);
    setFoods([]);
    setAdminSettings(null);
    setAdminProviderStatus([]);
  }

  function navigate(nextScreen: Screen, options: { settingsTab?: SettingsTab } = {}) {
    if (nextScreen === "add") {
      setAddLogDate(screen === "diary" ? diaryDate : todayIso());
    }
    if (nextScreen === "settings" && options.settingsTab) {
      setSettingsTab(options.settingsTab);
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
          guidance={guidance}
          goal={goal}
          healthDaily={healthDaily}
          healthProviders={healthProviders}
          households={households}
          macroPercents={macroPercents}
          plannedMeals={plannedMeals}
          leftovers={leftovers}
          user={user}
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
          onLogFood={async (food, mealType) => {
            await api.createMealLog(token, {
              food_id: food.id,
              meal_type: mealType,
              serving_multiplier: 1,
              logged_at: loggedAtForDate(todayIso()),
              pull_from_pantry: true
            });
            setNotice(`${food.name} logged.`);
            await refreshAppData();
          }}
          onLogLeftover={async (leftover, mealType, servings) => {
            await api.logLeftover(token, leftover.id, {
              meal_type: mealType,
              servings
            });
            setNotice(`${leftover.title} logged.`);
            await refreshAppData();
          }}
          onLogPlannedMeal={async (plannedMeal) => {
            await api.logPlannedMeal(token, plannedMeal.id);
            setNotice(`${plannedMeal.title} logged.`);
            await refreshAppData();
          }}
          onSetupNavigate={(target) => {
            if (target.screen === "settings") {
              navigate("settings", { settingsTab: target.tab });
              return;
            }
            navigate(target.screen);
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
          initialTab={settingsTab}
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
