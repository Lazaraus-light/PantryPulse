import { AlertTriangle, BookOpen, Copy, Database, Download, LogOut, MailPlus, Package, Palette, Settings, Shield, ShoppingCart, Smartphone, Target, Trash2, Upload, UserCircle, Users } from "lucide-react";
import { useEffect, useState } from "react";
import type { ChangeEvent, FormEvent } from "react";
import { ThemeSelector } from "../components/ThemeSelector";
import { AdminView } from "../features/admin/AdminView";
import { GoalsView } from "../features/goals/GoalsView";
import { HealthBridgeTokensView } from "../features/health/HealthBridgeTokensView";
import { HouseholdView } from "../features/households/HouseholdView";
import { PantryView } from "../features/pantry/PantryView";
import { RecipesView } from "../features/recipes/RecipesView";
import { ShoppingListsView } from "../features/shopping/ShoppingListsView";
import { StatusView } from "../features/status/StatusView";
import { api } from "../services/api";
import type { AdminProviderStatus, AdminSettings, AiStatus, ExternalRecipeProvider, FederationStatus, Food, Goal, HealthProvider, Household, Invitation, User } from "../types";

type SettingsTab = "profile" | "goals" | "household" | "pantry" | "shopping" | "recipes" | "theme" | "status" | "devices" | "admin" | "data";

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
  serverStatus,
  token,
  user,
  onChanged,
  onError,
  onGoalSaved,
  onRefresh,
  onSignOut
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
  serverStatus: "checking" | "online" | "offline";
  token: string;
  user: User;
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
  onGoalSaved: (goal: Goal) => void;
  onRefresh: () => Promise<void>;
  onSignOut: () => void;
}) {
  const [tab, setTab] = useState<SettingsTab>("profile");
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

  useEffect(() => {
    if (tab === "profile") {
      void loadInvitations();
    }
  }, [tab, token]);

  async function downloadAccountExport() {
    setExportBusy(true);
    try {
      const accountExport = await api.exportAccount(token);
      const blob = new Blob([JSON.stringify(accountExport, null, 2)], {
        type: "application/json"
      });
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = `pantrypulse-export-${new Date().toISOString().slice(0, 10)}.json`;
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
        <div className="segmented settings-tabs">
          <button className={tab === "profile" ? "active" : ""} onClick={() => setTab("profile")} type="button">
            <UserCircle size={16} />
            Profile
          </button>
          <button className={tab === "goals" ? "active" : ""} onClick={() => setTab("goals")} type="button">
            <Target size={16} />
            Goals
          </button>
          <button className={tab === "household" ? "active" : ""} onClick={() => setTab("household")} type="button">
            <Users size={16} />
            Household
          </button>
          <button className={tab === "pantry" ? "active" : ""} onClick={() => setTab("pantry")} type="button">
            <Package size={16} />
            Pantry
          </button>
          <button className={tab === "shopping" ? "active" : ""} onClick={() => setTab("shopping")} type="button">
            <ShoppingCart size={16} />
            Shopping
          </button>
          <button className={tab === "recipes" ? "active" : ""} onClick={() => setTab("recipes")} type="button">
            <BookOpen size={16} />
            Recipes
          </button>
          <button className={tab === "theme" ? "active" : ""} onClick={() => setTab("theme")} type="button">
            <Palette size={16} />
            Theme
          </button>
          <button className={tab === "status" ? "active" : ""} onClick={() => setTab("status")} type="button">
            <Shield size={16} />
            Status
          </button>
          <button className={tab === "devices" ? "active" : ""} onClick={() => setTab("devices")} type="button">
            <Smartphone size={16} />
            Devices
          </button>
          {isAdmin ? (
            <button className={tab === "admin" ? "active" : ""} onClick={() => setTab("admin")} type="button">
              <Settings size={16} />
              Admin
            </button>
          ) : null}
          <button className={tab === "data" ? "active" : ""} onClick={() => setTab("data")} type="button">
            <Database size={16} />
            Data
          </button>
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
            </dl>
            <button className="secondary-button settings-action" onClick={onSignOut} type="button">
              <LogOut size={18} />
              Sign out
            </button>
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

      {tab === "status" ? (
        <StatusView
          adminSettings={adminSettings}
          adminProviderStatus={adminProviderStatus}
          aiStatus={aiStatus}
          externalRecipeProviders={externalRecipeProviders}
          federation={federation}
          healthProviders={healthProviders}
          onRefresh={onRefresh}
          serverStatus={serverStatus}
          user={user}
        />
      ) : null}

      {tab === "devices" ? (
        <HealthBridgeTokensView
          healthProviders={healthProviders}
          token={token}
          onChanged={onChanged}
          onError={onError}
        />
      ) : null}

      {tab === "admin" && isAdmin ? (
        <AdminView
          user={user}
          adminSettings={adminSettings}
          adminProviderStatus={adminProviderStatus}
          federation={federation}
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
                <span>Deleting your account removes your private PantryPulse data and cannot be undone.</span>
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
