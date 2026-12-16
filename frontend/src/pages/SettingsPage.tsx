import { AlertTriangle, BookOpen, Copy, Database, Download, KeyRound, LogOut, MailPlus, Package, Palette, Save, Settings, ShoppingCart, Smartphone, Target, Trash2, Upload, UserCircle, Users } from "lucide-react";
import { useEffect, useState } from "react";
import type { ChangeEvent, FormEvent, ReactElement } from "react";
import { ThemeSelector } from "../components/ThemeSelector";
import { AdminView } from "../features/admin/AdminView";
import { GoalsView } from "../features/goals/GoalsView";
import { AndroidSyncPanel } from "../features/health/AndroidSyncPanel";
import { HealthConsentCard } from "../features/health/HealthConsentCard";
import { HealthBridgeTokensView } from "../features/health/HealthBridgeTokensView";
import { HouseholdView } from "../features/households/HouseholdView";
import { PantryView } from "../features/pantry/PantryView";
import { RecipesView } from "../features/recipes/RecipesView";
import { ShoppingListsView } from "../features/shopping/ShoppingListsView";
import type { SettingsTab } from "../routes/routes";
import { androidApp, isAndroidApp } from "../services/androidApp";
import { api } from "../services/api";
import type { AdminProviderStatus, AdminSettings, AiStatus, ExternalRecipeProvider, FederationStatus, Food, Goal, HealthConsentStatus, HealthProvider, Household, Invitation, User } from "../types";
import { confirmAction } from "../utils/confirm";
import { estimateProfileMetrics } from "../utils/goalEstimates";

const settingsTabMeta: Record<SettingsTab, { icon: ReactElement; label: string }> = {
  profile: { icon: <UserCircle size={16} />, label: "Profile" },
  goals: { icon: <Target size={16} />, label: "Goals" },
  household: { icon: <Users size={16} />, label: "Household" },
  pantry: { icon: <Package size={16} />, label: "Pantry" },
  shopping: { icon: <ShoppingCart size={16} />, label: "Shopping" },
  recipes: { icon: <BookOpen size={16} />, label: "Recipes" },
  theme: { icon: <Palette size={16} />, label: "Theme" },
  devices: { icon: <Smartphone size={16} />, label: "Devices" },
  admin: { icon: <Settings size={16} />, label: "Admin" },
  data: { icon: <Database size={16} />, label: "Data" }
};

const settingsGroups: Array<{ label: string; tabs: SettingsTab[] }> = [
  { label: "Account", tabs: ["profile", "data", "theme"] },
  { label: "Nutrition", tabs: ["goals"] },
  { label: "Inventory", tabs: ["pantry", "shopping", "recipes"] },
  { label: "Sharing", tabs: ["household"] },
  { label: "Devices", tabs: ["devices"] },
  { label: "Operations", tabs: ["admin"] }
];

export function SettingsPage({
  adminSettings,
  adminProviderStatus,
  federation,
  foods,
  goal,
  households,
  aiStatus,
  externalRecipeProviders,
  healthProviders,
  initialTab,
  serverStatus,
  token,
  user,
  onChanged,
  onError,
  onGoalSaved,
  onRefresh,
  onUserSaved,
  onSignOut,
  onSessionRenewed,
  healthConsent,
  onHealthConsentChange
}: {
  adminSettings: AdminSettings | null;
  adminProviderStatus: AdminProviderStatus[];
  aiStatus: AiStatus | null;
  externalRecipeProviders: ExternalRecipeProvider[];
  federation: FederationStatus | null;
  foods: Food[];
  goal: Goal;
  healthProviders: HealthProvider[];
  households: Household[];
  initialTab?: SettingsTab;
  serverStatus: "checking" | "online" | "offline";
  token: string;
  user: User;
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
  onGoalSaved: (goal: Goal) => void;
  onRefresh: () => Promise<void>;
  onUserSaved: (user: User) => void;
  onSignOut: () => void;
  onSessionRenewed?: (token: string, user: User) => void;
  /** `null` while loading; body measurements are locked without consent. */
  healthConsent?: HealthConsentStatus | null;
  onHealthConsentChange?: (status: HealthConsentStatus) => void | Promise<void>;
}) {
  const [tab, setTab] = useState<SettingsTab>("profile");
  const [profileBusy, setProfileBusy] = useState(false);
  const [displayName, setDisplayName] = useState(user.display_name);
  const [weightKg, setWeightKg] = useState(optionalNumberValue(user.weight_kg));
  const [heightCm, setHeightCm] = useState(optionalNumberValue(user.height_cm));
  const [bodyFatPercent, setBodyFatPercent] = useState(optionalNumberValue(user.body_fat_percent));
  const [birthYear, setBirthYear] = useState(optionalNumberValue(user.birth_year));
  const [sexForBmr, setSexForBmr] = useState(user.sex_for_bmr ?? "");
  const [passwordBusy, setPasswordBusy] = useState(false);
  const [currentPassword, setCurrentPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [exportBusy, setExportBusy] = useState(false);
  const [importBusy, setImportBusy] = useState(false);
  const [importSummary, setImportSummary] = useState("");
  const [deleteBusy, setDeleteBusy] = useState(false);
  const [deletePassword, setDeletePassword] = useState("");
  const [deleteConfirmation, setDeleteConfirmation] = useState("");
  const [invitations, setInvitations] = useState<Invitation[]>([]);
  const [inviteEmail, setInviteEmail] = useState("");
  const [inviteNote, setInviteNote] = useState("");
  const [inviteDays, setInviteDays] = useState(14);
  const [inviteToken, setInviteToken] = useState("");
  const [inviteBusy, setInviteBusy] = useState(false);
  const isAdmin = user.is_admin;
  const profileEstimate = estimateProfileMetrics(user);

  useEffect(() => {
    setDisplayName(user.display_name);
    setWeightKg(optionalNumberValue(user.weight_kg));
    setHeightCm(optionalNumberValue(user.height_cm));
    setBodyFatPercent(optionalNumberValue(user.body_fat_percent));
    setBirthYear(optionalNumberValue(user.birth_year));
    setSexForBmr(user.sex_for_bmr ?? "");
  }, [user.id, user.display_name, user.weight_kg, user.height_cm, user.body_fat_percent, user.birth_year, user.sex_for_bmr]);

  useEffect(() => {
    if (tab === "profile") {
      void loadInvitations();
    }
  }, [tab, token]);

  useEffect(() => {
    if (initialTab) {
      setTab(initialTab);
    }
  }, [initialTab]);

  async function saveProfile(event: FormEvent) {
    event.preventDefault();
    setProfileBusy(true);
    try {
      const updated = await api.updateProfile(token, {
        display_name: displayName,
        weight_kg: numberOrNull(weightKg),
        height_cm: numberOrNull(heightCm),
        body_fat_percent: numberOrNull(bodyFatPercent),
        birth_year: integerOrNull(birthYear),
        sex_for_bmr: sexForBmr || null
      });
      onUserSaved(updated);
      await onChanged("Profile updated.");
    } catch (error) {
      onError(error);
    } finally {
      setProfileBusy(false);
    }
  }

  const measurementsLocked = Boolean(healthConsent && !healthConsent.consent);

  async function changePassword(event: FormEvent) {
    event.preventDefault();
    if (newPassword !== confirmPassword) {
      onError(new Error("New passwords do not match"));
      return;
    }
    setPasswordBusy(true);
    try {
      const response = await api.changePassword(token, {
        current_password: currentPassword,
        new_password: newPassword
      });
      if (response.token && onSessionRenewed) {
        onSessionRenewed(response.token, response.user);
      } else {
        onUserSaved(response.user);
      }
      setCurrentPassword("");
      setNewPassword("");
      setConfirmPassword("");
      await onChanged("Password updated.");
    } catch (error) {
      onError(error);
    } finally {
      setPasswordBusy(false);
    }
  }

  async function downloadAccountExport() {
    setExportBusy(true);
    try {
      const accountExport = await api.exportAccount(token);
      const content = JSON.stringify(accountExport, null, 2);
      const fileName = `pantrypulse-export-${new Date().toISOString().slice(0, 10)}.json`;
      if (isAndroidApp()) {
        // Browser downloads don't work inside the Android app; it saves the file itself.
        const { saved } = await androidApp.saveFile(fileName, "application/json", content);
        if (saved) await onChanged("Account export saved.");
        return;
      }
      const blob = new Blob([content], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = fileName;
      link.click();
      URL.revokeObjectURL(url);
      await onChanged("Account export downloaded.");
    } catch (error) {
      onError(error);
    } finally {
      setExportBusy(false);
    }
  }

  async function deleteAccount(event: FormEvent) {
    event.preventDefault();
    setDeleteBusy(true);
    try {
      await api.deleteAccount(token, {
        password: deletePassword,
        confirmation: deleteConfirmation
      });
      onSignOut();
    } catch (error) {
      onError(error);
    } finally {
      setDeleteBusy(false);
    }
  }

  async function uploadAccountExport(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    if (!file) {
      return;
    }
    setImportBusy(true);
    setImportSummary("");
    try {
      const parsed = JSON.parse(await file.text());
      const result = await api.importAccount(token, { export: parsed });
      const importedCount = Object.values(result.imported).reduce((total, count) => total + count, 0);
      const skippedText = result.skipped.length ? ` ${result.skipped.length} items skipped.` : "";
      setImportSummary(`Imported ${importedCount} records.${skippedText}`);
      await onRefresh();
      await onChanged("Account data uploaded.");
    } catch (error) {
      onError(error);
    } finally {
      event.target.value = "";
      setImportBusy(false);
    }
  }

  async function loadInvitations() {
    try {
      setInvitations(await api.invitations(token));
    } catch (error) {
      onError(error);
    }
  }

  async function createInvitation(event: FormEvent) {
    event.preventDefault();
    setInviteBusy(true);
    setInviteToken("");
    try {
      const response = await api.createInvitation(token, {
        invited_email: inviteEmail || null,
        note: inviteNote || null,
        expires_in_days: inviteDays
      });
      setInviteToken(response.token);
      setInvitations((current) => [response.invitation, ...current]);
      setInviteEmail("");
      setInviteNote("");
      await onChanged("Invitation created.");
    } catch (error) {
      onError(error);
    } finally {
      setInviteBusy(false);
    }
  }

  async function revokeInvitation(invitationId: string) {
    if (!confirmAction("Revoke this invitation code?")) {
      return;
    }
    try {
      await api.revokeInvitation(token, invitationId);
      await loadInvitations();
      await onChanged("Invitation revoked.");
    } catch (error) {
      onError(error);
    }
  }

  async function copyInviteToken() {
    if (!inviteToken || !navigator.clipboard) {
      return;
    }
    await navigator.clipboard.writeText(inviteToken);
    await onChanged("Invitation code copied.");
  }

  return (
    <section className="view-stack">
      <section className="panel">
        <div className="section-heading">
          <h2>Settings</h2>
          <Settings size={20} />
        </div>
        <div className="settings-tab-groups">
          {settingsGroups.map((group) => {
            const visibleTabs = group.tabs.filter((entry) => entry !== "admin" || isAdmin);
            if (visibleTabs.length === 0) {
              return null;
            }
            return (
              <div className="settings-tab-group" key={group.label}>
                <span>{group.label}</span>
                <div className="segmented settings-tabs">
                  {visibleTabs.map((entry) => (
                    <button className={tab === entry ? "active" : ""} key={entry} onClick={() => setTab(entry)} type="button">
                      {settingsTabMeta[entry].icon}
                      {settingsTabMeta[entry].label}
                    </button>
                  ))}
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {tab === "profile" ? (
        <>
          <section className="panel">
            <div className="section-heading">
              <h2>Profile</h2>
              <UserCircle size={20} />
            </div>
            <dl className="settings-list">
              <div><dt>Email</dt><dd>{user.email}</dd></div>
              <div><dt>Name</dt><dd>{user.display_name}</dd></div>
              <div><dt>Weight</dt><dd>{formatProfileMetric(user.weight_kg, "kg")}</dd></div>
              <div><dt>Height</dt><dd>{formatProfileMetric(user.height_cm, "cm")}</dd></div>
              <div><dt>Body fat</dt><dd>{formatProfileMetric(user.body_fat_percent, "%")}</dd></div>
              <div><dt>Birth year</dt><dd>{user.birth_year ?? "Not set"}</dd></div>
              <div><dt>BMI</dt><dd>{formatBmi(profileEstimate.bmi, profileEstimate.bmiCategory)}</dd></div>
              <div><dt>BMR</dt><dd>{formatBmr(profileEstimate.bmrCalories, profileEstimate.bmrBasis)}</dd></div>
            </dl>
            <form className="form-grid" onSubmit={saveProfile}>
              <div className="number-grid">
                <label>
                  Name
                  <input value={displayName} onChange={(event) => setDisplayName(event.target.value)} required />
                </label>
                <label>
                  Weight (kg)
                  <input value={weightKg} disabled={measurementsLocked} onChange={(event) => setWeightKg(event.target.value)} min="1" max="500" step="0.1" type="number" />
                </label>
                <label>
                  Height (cm)
                  <input value={heightCm} disabled={measurementsLocked} onChange={(event) => setHeightCm(event.target.value)} min="30" max="260" step="0.1" type="number" />
                </label>
                <label>
                  Body fat (%)
                  <input value={bodyFatPercent} disabled={measurementsLocked} onChange={(event) => setBodyFatPercent(event.target.value)} min="0" max="80" step="0.1" type="number" />
                </label>
                <label>
                  Birth year
                  <input value={birthYear} disabled={measurementsLocked} onChange={(event) => setBirthYear(event.target.value)} min="1900" max={new Date().getFullYear() - 13} step="1" type="number" />
                </label>
                <label>
                  Sex for BMR formula
                  <select disabled={measurementsLocked} value={sexForBmr} onChange={(event) => setSexForBmr(event.target.value)}>
                    <option value="">Not set</option>
                    <option value="female">Female</option>
                    <option value="male">Male</option>
                  </select>
                </label>
              </div>
              {measurementsLocked ? (
                <p className="notice">Body measurements are health data. Give health data consent under Settings › Data to add or change them.</p>
              ) : null}
              <button className="primary-button" disabled={profileBusy || !displayName.trim()} type="submit">
                <Save size={18} />
                Save profile
              </button>
            </form>
            <button className="secondary-button settings-action" onClick={onSignOut} type="button">
              <LogOut size={18} />
              Sign out
            </button>
          </section>

          <section className="panel">
            <div className="section-heading">
              <h2>Password</h2>
              <KeyRound size={20} />
            </div>
            {user.must_change_password ? (
              <div className="inline-alert">
                <AlertTriangle size={18} />
                <span>Set a new password before continuing with this account.</span>
              </div>
            ) : null}
            <form className="form-grid" onSubmit={changePassword}>
              <label>
                Current password
                <input
                  autoComplete="current-password"
                  value={currentPassword}
                  onChange={(event) => setCurrentPassword(event.target.value)}
                  type="password"
                  required
                />
              </label>
              <div className="number-grid">
                <label>
                  New password
                  <input
                    autoComplete="new-password"
                    minLength={10}
                    value={newPassword}
                    onChange={(event) => setNewPassword(event.target.value)}
                    type="password"
                    required
                  />
                </label>
                <label>
                  Confirm new password
                  <input
                    autoComplete="new-password"
                    minLength={10}
                    value={confirmPassword}
                    onChange={(event) => setConfirmPassword(event.target.value)}
                    type="password"
                    required
                  />
                </label>
              </div>
              <button className="primary-button" disabled={passwordBusy || !currentPassword || !newPassword || newPassword !== confirmPassword} type="submit">
                <KeyRound size={18} />
                Update password
              </button>
            </form>
          </section>

          <section className="panel">
            <div className="section-heading">
              <h2>Invitations</h2>
              <MailPlus size={20} />
            </div>
            <form className="form-grid" onSubmit={createInvitation}>
              <label>
                Email
                <input value={inviteEmail} onChange={(event) => setInviteEmail(event.target.value)} type="email" />
              </label>
              <label>
                Note
                <input value={inviteNote} onChange={(event) => setInviteNote(event.target.value)} />
              </label>
              <label>
                Expires in days
                <input min={1} max={90} type="number" value={inviteDays} onChange={(event) => setInviteDays(Number(event.target.value))} />
              </label>
              <button className="primary-button" disabled={inviteBusy} type="submit">
                <MailPlus size={18} />
                Create invitation
              </button>
            </form>
            {inviteToken ? (
              <div className="token-box">
                <label>
                  Invitation code
                  <textarea readOnly rows={3} value={inviteToken} />
                </label>
                <button className="secondary-button settings-action" onClick={() => void copyInviteToken()} type="button">
                  <Copy size={18} />
                  Copy code
                </button>
              </div>
            ) : null}
            <div className="invitation-list">
              {invitations.length === 0 ? (
                <p className="empty-state">No invitations created yet.</p>
              ) : (
                invitations.map((invitation) => (
                  <article className="invitation-row" key={invitation.id}>
                    <div>
                      <strong>{invitation.invited_email || "Open invitation"}</strong>
                      <span>{invitation.status} · expires {new Date(invitation.expires_at).toLocaleDateString()}</span>
                    </div>
                    <button
                      className="icon-button danger"
                      disabled={invitation.status !== "active"}
                      onClick={() => void revokeInvitation(invitation.id)}
                      type="button"
                      aria-label="Revoke invitation"
                    >
                      <Trash2 size={17} />
                    </button>
                  </article>
                ))
              )}
            </div>
          </section>
        </>
      ) : null}

      {tab === "goals" ? (
        <GoalsView
          goal={goal}
          token={token}
          user={user}
          onSaved={onGoalSaved}
          onError={onError}
        />
      ) : null}

      {tab === "household" ? (
        <HouseholdView
          token={token}
          households={households}
          onChanged={onChanged}
          onError={onError}
        />
      ) : null}

      {tab === "pantry" ? (
        <PantryView
          foods={foods}
          households={households}
          token={token}
          onChanged={onChanged}
          onError={onError}
        />
      ) : null}

      {tab === "shopping" ? (
        <ShoppingListsView
          foods={foods}
          households={households}
          token={token}
          onChanged={onChanged}
          onError={onError}
        />
      ) : null}

      {tab === "recipes" ? (
        <RecipesView
          foods={foods}
          households={households}
          token={token}
          onChanged={onChanged}
          onError={onError}
        />
      ) : null}

      {tab === "theme" ? (
        <section className="panel">
          <div className="section-heading">
            <h2>Theme</h2>
            <Palette size={20} />
          </div>
          <ThemeSelector />
        </section>
      ) : null}

      {tab === "devices" ? (
        <>
          {isAndroidApp() ? (
            <AndroidSyncPanel
              token={token}
              healthConsent={healthConsent ?? null}
              onChanged={onChanged}
              onError={onError}
            />
          ) : null}
          <HealthBridgeTokensView
            healthProviders={healthProviders}
            token={token}
            onChanged={onChanged}
            onError={onError}
          />
        </>
      ) : null}

      {tab === "admin" && isAdmin ? (
        <AdminView
          user={user}
          adminSettings={adminSettings}
          adminProviderStatus={adminProviderStatus}
          aiStatus={aiStatus}
          externalRecipeProviders={externalRecipeProviders}
          federation={federation}
          healthProviders={healthProviders}
          onRefresh={onRefresh}
          serverStatus={serverStatus}
          token={token}
          onChanged={onChanged}
          onError={onError}
        />
      ) : null}

      {tab === "data" && healthConsent ? (
        <HealthConsentCard
          token={token}
          status={healthConsent}
          onStatusChange={(next) => onHealthConsentChange?.(next)}
          onError={onError}
        />
      ) : null}

      {tab === "data" ? (
        <section className="panel">
          <div className="section-heading">
            <h2>Data</h2>
            <Database size={20} />
          </div>
          <div className="data-action-stack">
            <button className="secondary-button settings-action" disabled={exportBusy} onClick={() => void downloadAccountExport()} type="button">
              <Download size={18} />
              Download my data
            </button>
            <label className={`secondary-button settings-action file-action ${importBusy ? "disabled" : ""}`}>
              <Upload size={18} />
              Upload my data
              <input
                accept="application/json,.json"
                disabled={importBusy}
                onChange={(event) => void uploadAccountExport(event)}
                type="file"
              />
            </label>
            {importSummary ? <p className="empty-state">{importSummary}</p> : null}

            <form className="form-grid danger-zone" onSubmit={deleteAccount}>
              <div className="inline-alert">
                <AlertTriangle size={18} />
                <span>
                  Deleting your account makes your private data unreadable right away. This can't be undone, not even
                  from a backup. Items you shared with a household stay with its other members.
                </span>
              </div>
              <label>
                Current password
                <input
                  autoComplete="current-password"
                  value={deletePassword}
                  onChange={(event) => setDeletePassword(event.target.value)}
                  type="password"
                  required
                />
              </label>
              <label>
                Type DELETE to confirm
                <input
                  value={deleteConfirmation}
                  onChange={(event) => setDeleteConfirmation(event.target.value)}
                  required
                />
              </label>
              <button
                className="secondary-button danger-button"
                disabled={deleteBusy || deleteConfirmation !== "DELETE" || !deletePassword}
                type="submit"
              >
                <Trash2 size={18} />
                Delete account
              </button>
            </form>
          </div>
        </section>
      ) : null}
    </section>
  );
}

function optionalNumberValue(value?: number | null) {
  return value == null ? "" : String(value);
}

function numberOrNull(value: string) {
  const trimmed = value.trim();
  return trimmed ? Number(trimmed) : null;
}

function integerOrNull(value: string) {
  const trimmed = value.trim();
  return trimmed ? Number.parseInt(trimmed, 10) : null;
}

function formatProfileMetric(value: number | null | undefined, unit: string) {
  return value == null ? "Not set" : `${value} ${unit}`;
}

function formatBmi(value?: number, category?: string) {
  return value == null ? "Not set" : `${value.toFixed(1)} (${category ?? "uncategorized"})`;
}

function formatBmr(value?: number, basis?: string) {
  return value == null ? "Not set" : `${Math.round(value)} kcal/day (${basis ?? "estimated"})`;
}
