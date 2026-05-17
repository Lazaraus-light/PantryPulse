import { Clipboard, RefreshCw, ShieldCheck } from "lucide-react";
import { StatusPill } from "../../components/ui";
import type { AdminProviderStatus, AdminSettings, AiStatus, ExternalRecipeProvider, FederationStatus, HealthProvider, User } from "../../types";
import { ProviderStatusList } from "./ProviderStatusList";

export function StatusView({
  adminSettings,
  adminProviderStatus,
  aiStatus,
  externalRecipeProviders,
  federation,
  healthProviders,
  onRefresh,
  serverStatus,
  user
}: {
  adminSettings: AdminSettings | null;
  adminProviderStatus: AdminProviderStatus[];
  aiStatus: AiStatus | null;
  externalRecipeProviders: ExternalRecipeProvider[];
  federation: FederationStatus | null;
  healthProviders: HealthProvider[];
  onRefresh: () => Promise<void>;
  serverStatus: "checking" | "online" | "offline";
  user: User;
}) {
  const featureDefaults = adminSettings?.feature_defaults ?? {};
  const showAdminProviderDetails = user.is_admin && adminProviderStatus.length > 0;
  const registrationLabel = adminSettings?.allow_public_registration || adminSettings?.registration_mode === "open"
    ? "open"
    : "User registration";

  return (
    <section className="view-stack">
      <section className="panel">
        <div className="section-heading">
          <h2>Instance</h2>
          <StatusPill label={serverStatus} tone={serverStatus === "online" ? "good" : "warn"} />
        </div>
        <dl className="settings-list">
          <div><dt>Mode</dt><dd>{adminSettings?.app_mode ?? import.meta.env.MODE}</dd></div>
          <div><dt>Registration</dt><dd>{registrationLabel}</dd></div>
          <div><dt>Federation</dt><dd>{federation?.enabled ? "enabled" : "disabled"}</dd></div>
          <div><dt>Privacy default</dt><dd>{federation?.private_by_default === false ? "shared" : "local"}</dd></div>
        </dl>
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>API</h2>
          <RefreshCw size={20} />
        </div>
        <dl className="settings-list">
          <div><dt>Backend</dt><dd>{serverStatus}</dd></div>
          <div><dt>OpenAPI</dt><dd><a href="/api/docs/openapi.json" target="_blank" rel="noreferrer">open</a></dd></div>
          <div><dt>Last check</dt><dd>{new Date().toLocaleTimeString()}</dd></div>
        </dl>
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Providers</h2>
          <Clipboard size={20} />
        </div>
        <ProviderStatusList
          adminProviders={showAdminProviderDetails ? adminProviderStatus : []}
          aiStatus={aiStatus}
          externalRecipeProviders={externalRecipeProviders}
          featureDefaults={featureDefaults}
          healthProviders={healthProviders}
          includeAdminOnly={user.is_admin}
          mode={showAdminProviderDetails ? "admin" : "status"}
        />
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Privacy Mode</h2>
          <ShieldCheck size={20} />
        </div>
        <dl className="settings-list">
          <div><dt>Food logs</dt><dd>local</dd></div>
          <div><dt>Health samples</dt><dd>private</dd></div>
          <div><dt>Household data</dt><dd>explicit share</dd></div>
          <div><dt>Never automatic</dt><dd>{federation?.never_shared_automatically.length ?? 0} classes</dd></div>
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

      {user.is_admin ? (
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
          </dl>
        </section>
      ) : null}
    </section>
  );
}
