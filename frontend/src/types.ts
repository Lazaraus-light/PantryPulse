export type User = {
  id: string;
  email: string;
  display_name: string;
  weight_kg?: number | null;
  height_cm?: number | null;
  body_fat_percent?: number | null;
  birth_year?: number | null;
  sex_for_bmr?: "male" | "female" | string | null;
  is_admin: boolean;
  must_change_password: boolean;
  password_changed_at?: string | null;
  role?: "admin" | string;
};

export type AuthResponse = {
  token: string;
  user: User;
};

export type Invitation = {
  id: string;
  invited_email?: string | null;
  note?: string | null;
  expires_at: string;
  accepted_by?: string | null;
  accepted_at?: string | null;
  revoked_at?: string | null;
  created_at: string;
  status: string;
};

export type CreateInvitationResponse = {
  token: string;
  invitation: Invitation;
};

export type PasswordResetRequestResponse = {
  message: string;
  delivery: string;
  reset_token?: string | null;
};

/** Consent to processing health data. Without it, health data can't be registered or viewed. */
export type HealthConsentStatus = {
  consent: boolean;
  updated_at: string | null;
  /** Set after consent is withdrawn: when the registered health data will be deleted. */
  purge_after: string | null;
  purged_at: string | null;
};

export type PasswordUpdateResponse = {
  user: User;
  /** New session after a password change; the change ends all earlier sessions. */
  token?: string;
};

export type AdminUser = {
  id: string;
  email: string;
  display_name: string;
  is_admin: boolean;
  is_active: boolean;
  must_change_password: boolean;
  temporary_password_used_at?: string | null;
  password_changed_at?: string | null;
  created_at: string;
  updated_at: string;
};

export type AdminUsersResponse = {
  users: AdminUser[];
};

export type AdminTemporaryPasswordResponse = {
  temporary_password: string;
  user: AdminUser;
};

export type AccountImportResponse = {
  imported: Record<string, number>;
  skipped: string[];
};

export type Food = {
  id: string;
  household_id?: string | null;
  barcode?: string | null;
  name: string;
  brand?: string | null;
  serving_size_amount: number;
  serving_size_unit: string;
  calories_per_serving: number;
  protein_g: number;
  carbs_g: number;
  fat_g: number;
  fiber_g: number;
  sugar_g: number;
  sodium_mg: number;
  source: string;
  visibility: string;
  is_favorite: boolean;
};

export type BarcodeLookupResponse = {
  barcode: string;
  source: "local" | "open_food_facts" | "not_found" | string;
  food?: Food | null;
  draft?: FoodDraftPayload | null;
  message: string;
};

export type FoodDraftPayload = {
  barcode?: string | null;
  name: string;
  brand?: string | null;
  serving_size_amount: number;
  serving_size_unit: string;
  calories_per_serving: number;
  protein_g: number;
  carbs_g: number;
  fat_g: number;
  fiber_g?: number | null;
  sugar_g?: number | null;
  sodium_mg?: number | null;
};

export type FoodEntryDraft = {
  id: string;
  source: string;
  status: string;
  raw_text: string;
  image_reference?: string | null;
  parsed_food: FoodDraftPayload;
  warnings: string[];
  created_at: string;
  updated_at: string;
};

export type ConfirmDraftResponse = {
  draft: FoodEntryDraft;
  food: Food;
};

export type AiStatus = {
  enabled: boolean;
  provider_mode: string;
  custom_endpoint_configured: boolean;
  auto_save_allowed: boolean;
};

export type Household = {
  id: string;
  name: string;
  role: string;
  created_at: string;
};

export type HouseholdMacroTotals = {
  calories: number;
  protein_g: number;
  carbs_g: number;
  fat_g: number;
  fiber_g: number;
  created_at?: string;
};

export type HouseholdAnalytics = {
  household_id: string;
  date: string;
  member_count: number;
  shared_meal_count: number;
  recipe_count: number;
  active_challenge_count: number;
  shared_meal_totals: HouseholdMacroTotals;
};

export type HouseholdSharedMeal = {
  id: string;
  household_id: string;
  created_by?: string | null;
  name: string;
  meal_type: string;
  served_at: string;
  servings: number;
  calories_per_serving: number;
  protein_g: number;
  carbs_g: number;
  fat_g: number;
  fiber_g: number;
  total_calories: number;
  total_protein_g: number;
  total_carbs_g: number;
  total_fat_g: number;
  total_fiber_g: number;
  notes?: string | null;
  created_at: string;
};

export type HouseholdRecipe = {
  id: string;
  household_id: string;
  created_by?: string | null;
  name: string;
  description?: string | null;
  servings: number;
  calories_per_serving: number;
  protein_g: number;
  carbs_g: number;
  fat_g: number;
  fiber_g: number;
  ingredients: string[];
  instructions: string[];
  created_at: string;
  updated_at: string;
};

export type HouseholdChallenge = {
  id: string;
  household_id: string;
  created_by?: string | null;
  name: string;
  description?: string | null;
  metric: string;
  target_value: number;
  start_date: string;
  end_date: string;
  total_value: number;
  my_value: number;
  created_at: string;
};

export type HouseholdChallengeCheckin = {
  id: string;
  challenge_id: string;
  user_id: string;
  checkin_date: string;
  value: number;
  note?: string | null;
  created_at: string;
};

export type ShoppingListItem = {
  id: string;
  shopping_list_id: string;
  food_id?: string | null;
  name: string;
  quantity?: number | null;
  quantity_unit?: string | null;
  checked: boolean;
  source: string;
  pantry_item_id?: string | null;
  recipe_id?: string | null;
  created_at: string;
  updated_at: string;
};

export type ShoppingList = {
  id: string;
  household_id?: string | null;
  name: string;
  status: string;
  visibility: string;
  items: ShoppingListItem[];
  created_at: string;
  updated_at: string;
};

export type PantryItem = {
  id: string;
  household_id?: string | null;
  food_id?: string | null;
  name: string;
  quantity?: number | null;
  quantity_unit?: string | null;
  storage_location?: string | null;
  low_stock_threshold?: number | null;
  expires_on?: string | null;
  visibility: string;
  status: string;
  notes?: string | null;
  is_low_stock: boolean;
  created_at: string;
  updated_at: string;
};

export type PantryScoreReason = {
  label: string;
  detail: string;
  tone: "good" | "warn" | "neutral" | "accent" | string;
};

export type PantryScoreResponse = {
  score: number;
  status: string;
  active_item_count: number;
  low_stock_count: number;
  expiring_soon_count: number;
  expired_count: number;
  missing_expiry_count: number;
  storage_location_count: number;
  reasons: PantryScoreReason[];
  next_actions: string[];
};

export type ExpiringPantryItem = {
  item: PantryItem;
  days_until_expiry: number;
  urgency: string;
};

export type RecipeIngredient = {
  food_id?: string | null;
  name: string;
  quantity?: number | null;
  quantity_unit?: string | null;
  notes?: string | null;
  has_pantry_item: boolean;
  has_enough_pantry: boolean;
  pantry_quantity?: number | null;
  pantry_item_ids: string[];
};

export type RecipePantryMatch = {
  all_ingredients_available: boolean;
  matched_count: number;
  missing_count: number;
};

export type Recipe = {
  id: string;
  household_id?: string | null;
  name: string;
  description?: string | null;
  servings: number;
  calories_per_serving: number;
  protein_g: number;
  carbs_g: number;
  fat_g: number;
  fiber_g: number;
  ingredients: RecipeIngredient[];
  instructions: string[];
  visibility: string;
  status: string;
  pantry_match: RecipePantryMatch;
  created_at: string;
  updated_at: string;
};

export type PantryConsumption = {
  ingredient_name: string;
  requested_quantity?: number | null;
  quantity_unit?: string | null;
  consumed_quantity: number;
  remaining_needed?: number | null;
  pantry_item_ids: string[];
};

export type RecipeLogResponse = {
  meal: MealLog;
  pantry_updates: PantryConsumption[];
};

export type MissingIngredient = {
  food_id?: string | null;
  name: string;
  quantity?: number | null;
  quantity_unit?: string | null;
  available_quantity?: number | null;
};

export type RecipeShoppingListResponse = {
  shopping_list?: ShoppingList | null;
  added_items: MissingIngredient[];
};

export type RecipeSuggestion = {
  recipe: Recipe;
  pantry_score: number;
  goal_score: number;
  total_score: number;
  suggested_serving_multiplier: number;
  missing_ingredients: MissingIngredient[];
  reasons: string[];
};

export type PlannedMeal = {
  id: string;
  household_id?: string | null;
  planned_date: string;
  meal_type: string;
  food_id?: string | null;
  recipe_id?: string | null;
  title: string;
  serving_multiplier: number;
  notes?: string | null;
  status: string;
  calories: number;
  protein_g: number;
  carbs_g: number;
  fat_g: number;
  fiber_g: number;
  created_at: string;
  updated_at: string;
};

export type PlannedMealLogResponse = {
  planned_meal: PlannedMeal;
  meal: MealLog;
};

export type PlannedMealsShoppingListResponse = {
  shopping_list?: ShoppingList | null;
  added_items: MissingIngredient[];
};

export type RecipeLeftover = {
  id: string;
  household_id?: string | null;
  recipe_id?: string | null;
  title: string;
  remaining_servings: number;
  original_servings: number;
  storage_location: string;
  expires_on?: string | null;
  status: string;
  notes?: string | null;
  calories_per_serving: number;
  protein_g: number;
  carbs_g: number;
  fat_g: number;
  fiber_g: number;
  created_at: string;
  updated_at: string;
};

export type LeftoverLogResponse = {
  leftover: RecipeLeftover;
  meal: MealLog;
};

export type ExternalRecipeProvider = {
  id: string;
  name: string;
  enabled: boolean;
  status: string;
};

export type ExternalRecipeSummary = {
  provider: string;
  external_id: string;
  name: string;
  category?: string | null;
  area?: string | null;
  thumbnail_url?: string | null;
  source_url?: string | null;
};

export type ExternalRecipeIngredient = {
  name: string;
  measure?: string | null;
};

export type ExternalRecipeDetail = {
  provider: string;
  external_id: string;
  name: string;
  category?: string | null;
  area?: string | null;
  instructions: string[];
  ingredients: ExternalRecipeIngredient[];
  thumbnail_url?: string | null;
  source_url?: string | null;
  youtube_url?: string | null;
};

export type ImportExternalRecipeResponse = {
  external: ExternalRecipeDetail;
  recipe: Recipe;
};

export type MealLog = {
  id: string;
  food_id?: string | null;
  meal_type: string;
  logged_at: string;
  serving_multiplier: number;
  food_name_snapshot: string;
  calories: number;
  protein_g: number;
  carbs_g: number;
  fat_g: number;
  fiber_g: number;
};

export type MacroTotals = {
  calories: number;
  protein_g: number;
  carbs_g: number;
  fat_g: number;
  fiber_g: number;
};

export type DailyMealsResponse = {
  date: string;
  totals: MacroTotals;
  meals: MealLog[];
};

export type GuidanceMacroBalance = {
  consumed: number;
  target: number;
  remaining: number;
  percent: number;
};

export type GuidanceItem = {
  title: string;
  detail: string;
  tone: "good" | "warn" | "neutral" | "accent" | string;
  action_label: string;
  action_target: string;
};

export type GuidanceRecipe = {
  recipe_id: string;
  title: string;
  calories: number;
  protein_g: number;
  pantry_score: number;
  goal_score: number;
  total_score: number;
  suggested_serving_multiplier: number;
  missing_ingredient_count: number;
  reason: string;
};

export type DailyGuidanceResponse = {
  date: string;
  summary: string;
  totals: MacroTotals;
  calories: GuidanceMacroBalance;
  protein_g: GuidanceMacroBalance;
  carbs_g: GuidanceMacroBalance;
  fat_g: GuidanceMacroBalance;
  fiber_g: GuidanceMacroBalance;
  items: GuidanceItem[];
  recipes: GuidanceRecipe[];
};

export type Goal = {
  id: string;
  target_calories: number;
  protein_g: number;
  carbs_g: number;
  fat_g: number;
  fiber_g: number;
  step_goal: number;
  goal_type: string;
  activity_level?: string;
  goal_pace_kg_per_week?: number;
  updated_at: string;
};

export type HealthProvider = {
  id: string;
  display_name: string;
  enabled: boolean;
  configured: boolean;
  status: string;
  connection_mode: string;
  supports_sync: boolean;
  capabilities: string[];
  privacy_note: string;
  last_synced_at?: string | null;
};

export type HealthSample = {
  id: string;
  provider_id: string;
  kind: string;
  value: number;
  unit: string;
  recorded_at: string;
  metadata: Record<string, string>;
  created_at: string;
};

export type HealthDailyTotals = {
  steps: number;
  calories_burned: number;
  workout_minutes: number;
  sleep_minutes: number;
  latest_weight_kg?: number | null;
  latest_body_fat_percent?: number | null;
};

export type DailyHealthResponse = {
  date: string;
  totals: HealthDailyTotals;
  samples: HealthSample[];
};

export type HealthTrendPoint = {
  date: string;
  latest_weight_kg?: number | null;
  latest_weight_recorded_at?: string | null;
  latest_body_fat_percent?: number | null;
  latest_body_fat_recorded_at?: string | null;
};

export type HealthTrendMetricSummary = {
  latest?: number | null;
  latest_date?: string | null;
  first?: number | null;
  first_date?: string | null;
  change?: number | null;
};

export type HealthTrendsResponse = {
  days: number;
  start_date: string;
  end_date: string;
  weight: HealthTrendMetricSummary;
  body_fat: HealthTrendMetricSummary;
  points: HealthTrendPoint[];
};

export type SyncHealthResponse = {
  provider_id: string;
  inserted: number;
  skipped: number;
  samples: HealthSample[];
};

export type HealthBridgeToken = {
  id: string;
  provider_id: string;
  label: string;
  scopes: string[];
  expires_at: string;
  last_used_at?: string | null;
  revoked_at?: string | null;
  created_at: string;
};

export type CreateHealthBridgeTokenResponse = {
  token: string;
  bridge_token: HealthBridgeToken;
};

export type FederationStatus = {
  enabled: boolean;
  private_by_default: boolean;
  shared_data_classes: string[];
  never_shared_automatically: string[];
};

export type AdminSettings = {
  app_mode: string;
  registration_mode: string;
  allow_public_registration: boolean;
  feature_defaults: Record<string, boolean>;
  runtime_settings: Record<string, unknown>;
};

export type AdminProviderStatus = {
  id: string;
  name: string;
  kind: string;
  enabled: boolean;
  configured: boolean;
  available: boolean;
  status: string;
  last_checked_at?: string | null;
  admin_notes: string[];
};

export type AdminProviderStatusResponse = {
  providers: AdminProviderStatus[];
};
