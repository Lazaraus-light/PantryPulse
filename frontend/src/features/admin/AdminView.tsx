import { Clipboard, RefreshCw, Settings, Shield, ShieldCheck } from "lucide-react";
import { StatusPill } from "../../components/ui";
import type { AdminProviderStatus, AdminSettings, AiStatus, ExternalRecipeProvider, FederationStatus, HealthProvider, User } from "../../types";
import { ProviderStatusList } from "./ProviderStatusList";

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
      </section>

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
          <h2>Provider status</h2>
          <Clipboard size={20} />
        </div>
        <ProviderStatusList adminProviders={adminProviderStatus} />
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Privacy guardrails</h2>
          <ShieldCheck size={20} />
        </div>
        <ul className="plain-list">
          {federation?.never_shared_automatically.map((item) => (
            <li key={item}>{item.replace(/_/g, " ")}</li>
          ))}
        </ul>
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

      <section className="panel">
        <div className="section-heading">
          <h2>Security notes</h2>
          <Shield size={20} />
        </div>
        <ul className="plain-list">
          <li>Provider diagnostics are admin-only.</li>
          <li>Normal users do not receive runtime configuration details.</li>
        </ul>
      </section>
    </section>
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
