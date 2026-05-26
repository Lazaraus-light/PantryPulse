import { AlertTriangle, CheckCircle2, Clipboard, Database, Info, PlugZap, RefreshCw, Settings, Shield, ShieldCheck, SlidersHorizontal } from "lucide-react";
import { useMemo, useState } from "react";
import { StatusPill } from "../../components/ui";
import type { AdminProviderStatus, AdminSettings, AiStatus, ExternalRecipeProvider, FederationStatus, HealthProvider, User } from "../../types";
import { ProviderStatusList } from "./ProviderStatusList";

type AdminSection = "overview" | "integrations" | "diagnostics" | "security";

const ADMIN_SECTIONS: Array<{ id: AdminSection; label: string }> = [
  { id: "overview", label: "Overview" },
  { id: "integrations", label: "Integrations" },
  { id: "diagnostics", label: "Diagnostics" },
  { id: "security", label: "Security" }
];

type AdminActionSeverity = "critical" | "warn" | "info";

export type AdminActionItem = {
  id: string;
  title: string;
  detail: string;
  severity: AdminActionSeverity;
  section: AdminSection;
};

export function AdminView({
  user,
  adminSettings,
  adminProviderStatus,
  aiStatus,
  externalRecipeProviders,
  federation,
  healthProviders,
  onRefresh,
  serverStatus
}: {
  user: User;
  adminSettings: AdminSettings | null;
  adminProviderStatus: AdminProviderStatus[];
  aiStatus: AiStatus | null;
  externalRecipeProviders: ExternalRecipeProvider[];
  federation: FederationStatus | null;
  healthProviders: HealthProvider[];
  onRefresh: () => Promise<void>;
  serverStatus: "checking" | "online" | "offline";
}) {
  const [section, setSection] = useState<AdminSection>("overview");

  const providerSummary = useMemo(() => summarizeProviders(adminProviderStatus), [adminProviderStatus]);
  const providersNeedingSetup = useMemo(
    () => adminProviderStatus.filter(providerNeedsSetup).slice(0, 5),
    [adminProviderStatus]
  );
  const actionItems = useMemo(
    () => buildAdminActionItems({
      adminProviderStatus,
      adminSettings,
      aiStatus,
      federation,
      serverStatus
    }),
    [adminProviderStatus, adminSettings, aiStatus, federation, serverStatus]
  );

  if (!user.is_admin) {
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
          <h2>Admin status</h2>
          <StatusPill label={serverStatus} tone={serverStatus === "online" ? "good" : "warn"} />
        </div>
        <dl className="settings-list">
          <div><dt>Mode</dt><dd>{adminSettings?.app_mode ?? "local"}</dd></div>
          <div><dt>Registration</dt><dd>{formatRegistration(adminSettings)}</dd></div>
          <div><dt>New users</dt><dd>Member accounts</dd></div>
          <div><dt>Federation</dt><dd>{String(federation?.enabled ?? false)}</dd></div>
          <div><dt>Backend</dt><dd>{serverStatus}</dd></div>
        </dl>
        <div className="segmented admin-section-tabs" aria-label="Admin sections">
          {ADMIN_SECTIONS.map((entry) => (
            <button
              className={section === entry.id ? "active" : ""}
              key={entry.id}
              onClick={() => setSection(entry.id)}
              type="button"
            >
              {entry.label}
            </button>
          ))}
        </div>
      </section>

      {section === "overview" ? (
        <>
          <section className="admin-summary-grid" aria-label="Admin overview">
            <article className="admin-summary-card">
              <Database size={20} />
              <span>Backend</span>
              <strong>{serverStatus}</strong>
              <StatusPill label={serverStatus} tone={serverStatus === "online" ? "good" : "warn"} />
            </article>
            <article className="admin-summary-card">
              <PlugZap size={20} />
              <span>Providers</span>
              <strong>{providerSummary.total ? `${providerSummary.available} / ${providerSummary.total} available` : "Not loaded"}</strong>
              <StatusPill
                label={providerSummaryLabel(providerSummary)}
                tone={providerSummaryTone(providerSummary)}
              />
            </article>
            <article className="admin-summary-card">
              <ShieldCheck size={20} />
              <span>Privacy</span>
              <strong>{federation?.private_by_default ? "Private by default" : "Review sharing"}</strong>
              <StatusPill label={federation?.enabled ? "federation on" : "local"} tone={federation?.enabled ? "accent" : "neutral"} />
            </article>
            <article className="admin-summary-card">
              <SlidersHorizontal size={20} />
              <span>Runtime</span>
              <strong>{adminSettings ? "Settings loaded" : "Limited status"}</strong>
              <StatusPill label={adminSettings ? "loaded" : "limited"} tone={adminSettings ? "good" : "warn"} />
            </article>
            <article className="admin-summary-card">
              <AlertTriangle size={20} />
              <span>Actions</span>
              <strong>{actionItems.length ? `${actionItems.length} item${actionItems.length === 1 ? "" : "s"}` : "Clear"}</strong>
              <StatusPill label={actionItems.length ? "review" : "ready"} tone={actionItems.length ? "warn" : "good"} />
            </article>
          </section>

          <section className="panel">
            <div className="section-heading">
              <h2>Operations queue</h2>
              <StatusPill
                label={actionItems.length ? `${actionItems.length} open` : "clear"}
                tone={actionItems.length ? "warn" : "good"}
              />
            </div>
            {actionItems.length ? (
              <div className="admin-action-list">
                {actionItems.slice(0, 6).map((item) => (
                  <article className={`admin-action-item ${item.severity}`} key={item.id}>
                    {actionIcon(item.severity)}
                    <div>
                      <strong>{item.title}</strong>
                      <span>{item.detail}</span>
                    </div>
                    <StatusPill label={item.section} tone={item.severity === "critical" ? "warn" : item.severity === "warn" ? "warn" : "neutral"} />
                  </article>
                ))}
              </div>
            ) : (
              <p className="empty-state">No admin actions are currently reported.</p>
            )}
          </section>

          <section className="panel">
            <div className="section-heading">
              <h2>Provider attention</h2>
              <StatusPill
                label={providersNeedingSetup.length ? `${providersNeedingSetup.length} shown` : "clear"}
                tone={providersNeedingSetup.length ? "warn" : "good"}
              />
            </div>
            {adminProviderStatus.length === 0 ? (
              <p className="empty-state">Provider status is not loaded.</p>
            ) : providersNeedingSetup.length ? (
              <div className="provider-grid">
                {providersNeedingSetup.map((provider) => (
                  <article className="provider-row" key={provider.id}>
                    <div>
                      <strong>{provider.name}</strong>
                      <span>{provider.kind} / {provider.status}</span>
                      {provider.admin_notes.length ? (
                        <ul className="provider-notes">
                          {provider.admin_notes.map((note) => (
                            <li key={`${provider.id}-${note}`}>{note}</li>
                          ))}
                        </ul>
                      ) : null}
                    </div>
                    <StatusPill label={provider.enabled ? "check" : "off"} tone={provider.enabled ? "warn" : "neutral"} />
                  </article>
                ))}
              </div>
            ) : (
              <p className="empty-state">No provider setup issues are currently reported.</p>
            )}
          </section>
        </>
      ) : null}

      {section === "integrations" ? (
        <>
          <section className="panel">
            <div className="section-heading">
              <h2>Provider summary</h2>
              <Clipboard size={20} />
            </div>
            <div className="admin-stat-list" aria-label="Provider status summary">
              <div><span>Total</span><strong>{providerSummary.total}</strong></div>
              <div><span>Enabled</span><strong>{providerSummary.enabled}</strong></div>
              <div><span>Configured</span><strong>{providerSummary.configured}</strong></div>
              <div><span>Available</span><strong>{providerSummary.available}</strong></div>
              <div><span>Disabled</span><strong>{providerSummary.disabled}</strong></div>
              <div><span>Needs setup</span><strong>{providerSummary.needsSetup}</strong></div>
            </div>
          </section>

          <section className="panel">
            <div className="section-heading">
              <h2>Provider status</h2>
              <Clipboard size={20} />
            </div>
            <ProviderStatusList adminProviders={adminProviderStatus} />
          </section>
        </>
      ) : null}

      {section === "diagnostics" ? (
        <>
          <section className="panel">
            <div className="section-heading">
              <h2>API</h2>
              <Settings size={20} />
            </div>
            <dl className="settings-list">
              <div><dt>OpenAPI</dt><dd><a href="/api/docs/openapi.json" target="_blank" rel="noreferrer">open</a></dd></div>
              <div><dt>Last check</dt><dd>{new Date().toLocaleTimeString()}</dd></div>
            </dl>
          </section>

          <section className="panel">
            <div className="section-heading">
              <h2>Build</h2>
              <span>{import.meta.env.MODE}</span>
            </div>
            <dl className="settings-list">
              <div><dt>Frontend</dt><dd>{import.meta.env.PROD ? "production" : "development"}</dd></div>
              <div><dt>HTTPS</dt><dd>nginx</dd></div>
            </dl>
          </section>

          <section className="panel">
            <div className="section-heading">
              <h2>Diagnostics</h2>
              <button className="secondary-button compact-button" onClick={() => void onRefresh()} type="button">
                <RefreshCw size={16} />
                Refresh
              </button>
            </div>
            <dl className="settings-list">
              <div><dt>Runtime settings</dt><dd>{adminSettings ? "loaded" : "limited"}</dd></div>
              <div><dt>AI endpoint</dt><dd>{aiStatus?.custom_endpoint_configured ? "configured" : "not configured"}</dd></div>
              <div><dt>Health providers</dt><dd>{healthProviders.length}</dd></div>
              <div><dt>Recipe providers</dt><dd>{externalRecipeProviders.length}</dd></div>
            </dl>
          </section>
        </>
      ) : null}

      {section === "security" ? (
        <>
          <section className="panel">
            <div className="section-heading">
              <h2>Privacy guardrails</h2>
              <ShieldCheck size={20} />
            </div>
            {federation?.never_shared_automatically.length ? (
              <ul className="plain-list">
                {federation.never_shared_automatically.map((item) => (
                  <li key={item}>{item.replace(/_/g, " ")}</li>
                ))}
              </ul>
            ) : (
              <p className="empty-state">No federation privacy guardrail data is loaded.</p>
            )}
          </section>

          <section className="panel">
            <div className="section-heading">
              <h2>Security notes</h2>
              <Shield size={20} />
            </div>
            <div className="admin-check-list">
              <SecurityCheck label="Provider diagnostics" detail="Admin-only endpoint and UI surface" state="good" />
              <SecurityCheck label="Normal-user status" detail="Runtime, build, OpenAPI, and provider details hidden" state="good" />
              <SecurityCheck label="Registration" detail={formatRegistration(adminSettings)} state={adminSettings?.allow_public_registration ? "watch" : "good"} />
              <SecurityCheck label="Federation privacy" detail={federation?.private_by_default ? "Private by default" : "Review sharing defaults"} state={federation?.private_by_default ? "good" : "watch"} />
              <SecurityCheck label="Account data" detail="Export, import, and deletion require authenticated sessions" state="good" />
            </div>
          </section>
        </>
      ) : null}
    </section>
  );
}

function SecurityCheck({
  detail,
  label,
  state
}: {
  detail: string;
  label: string;
  state: "good" | "watch";
}) {
  return (
    <article className="admin-check-item">
      {state === "good" ? <CheckCircle2 size={18} /> : <AlertTriangle size={18} />}
      <div>
        <strong>{label}</strong>
        <span>{detail}</span>
      </div>
      <StatusPill label={state === "good" ? "ok" : "review"} tone={state === "good" ? "good" : "warn"} />
    </article>
  );
}

function formatRegistration(adminSettings: AdminSettings | null) {
  if (adminSettings?.allow_public_registration) {
    return "Open user registration";
  }
  if (adminSettings?.registration_mode === "first_user_then_invite") {
    return "User registration";
  }
  return adminSettings?.registration_mode ?? "User registration";
}

function summarizeProviders(providers: AdminProviderStatus[]) {
  return {
    total: providers.length,
    enabled: providers.filter((provider) => provider.enabled).length,
    configured: providers.filter((provider) => provider.configured).length,
    available: providers.filter((provider) => provider.enabled && provider.available).length,
    disabled: providers.filter((provider) => !provider.enabled).length,
    needsSetup: providers.filter(providerNeedsSetup).length
  };
}

function providerSummaryLabel(summary: ReturnType<typeof summarizeProviders>) {
  if (summary.total === 0) {
    return "not loaded";
  }
  if (summary.needsSetup) {
    return `${summary.needsSetup} need setup`;
  }
  return "ready";
}

function providerSummaryTone(summary: ReturnType<typeof summarizeProviders>) {
  if (summary.total === 0 || summary.needsSetup) {
    return "warn" as const;
  }
  return "good" as const;
}

function providerNeedsSetup(provider: AdminProviderStatus) {
  return provider.configured === false || (provider.enabled && !provider.available) || provider.admin_notes.length > 0;
}

export function buildAdminActionItems({
  adminProviderStatus,
  adminSettings,
  aiStatus,
  federation,
  serverStatus
}: {
  adminProviderStatus: AdminProviderStatus[];
  adminSettings: AdminSettings | null;
  aiStatus: AiStatus | null;
  federation: FederationStatus | null;
  serverStatus: "checking" | "online" | "offline";
}): AdminActionItem[] {
  const items: AdminActionItem[] = [];

  if (serverStatus !== "online") {
    items.push({
      id: "backend-status",
      title: "Backend reachability",
      detail: serverStatus === "checking" ? "Backend health check is still pending." : "Backend health check is offline.",
      severity: "critical",
      section: "diagnostics"
    });
  }

  if (!adminSettings) {
    items.push({
      id: "runtime-settings",
      title: "Runtime settings",
      detail: "Admin runtime settings are not loaded.",
      severity: "warn",
      section: "diagnostics"
    });
  }

  if (federation && !federation.private_by_default) {
    items.push({
      id: "federation-privacy",
      title: "Federation privacy",
      detail: "Sharing defaults need review before federated use.",
      severity: "critical",
      section: "security"
    });
  }

  if (adminSettings?.allow_public_registration) {
    items.push({
      id: "public-registration",
      title: "Public registration is open",
      detail: "ALTCHA and throttling are active, but signup volume should be monitored.",
      severity: "info",
      section: "security"
    });
  }

  if (aiStatus?.enabled && aiStatus.provider_mode === "custom" && !aiStatus.custom_endpoint_configured) {
    items.push({
      id: "ai-endpoint",
      title: "AI provider endpoint",
      detail: "AI assist is enabled but the custom endpoint is not configured.",
      severity: "warn",
      section: "integrations"
    });
  }

  adminProviderStatus
    .filter(providerNeedsSetup)
    .slice(0, 5)
    .forEach((provider) => {
      items.push({
        id: `provider-${provider.id}`,
        title: `${provider.name} setup`,
        detail: provider.admin_notes[0] ?? `${provider.kind} provider is ${provider.status}.`,
        severity: provider.enabled && !provider.available ? "warn" : "info",
        section: "integrations"
      });
    });

  return items.sort((left, right) => severityRank(left.severity) - severityRank(right.severity));
}

function severityRank(severity: AdminActionSeverity) {
  if (severity === "critical") {
    return 0;
  }
  if (severity === "warn") {
    return 1;
  }
  return 2;
}

function actionIcon(severity: AdminActionSeverity) {
  if (severity === "critical" || severity === "warn") {
    return <AlertTriangle size={18} />;
  }
  return <Info size={18} />;
}
