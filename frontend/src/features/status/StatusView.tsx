import { Clipboard, RefreshCw, ShieldCheck } from "lucide-react";
import { StatusPill } from "../../components/ui";
import type { AdminSettings, AiStatus, FederationStatus, HealthProvider, User } from "../../types";

export function StatusView({
  adminSettings,
  aiStatus,
  federation,
  healthProviders,
  onRefresh,
  serverStatus,
  user
}: {
  adminSettings: AdminSettings | null;
  aiStatus: AiStatus | null;
  federation: FederationStatus | null;
  healthProviders: HealthProvider[];
  onRefresh: () => Promise<void>;
  serverStatus: "checking" | "online" | "offline";
  user: User;
}) {
  const featureDefaults = adminSettings?.feature_defaults ?? {};

  return (
    <section className="view-stack">
      <section className="panel">
        <div className="section-heading">
          <h2>Instance</h2>
          <StatusPill label={serverStatus} tone={serverStatus === "online" ? "good" : "warn"} />
        </div>
        <dl className="settings-list">
          <div><dt>Mode</dt><dd>{adminSettings?.app_mode ?? import.meta.env.MODE}</dd></div>
          <div><dt>Registration</dt><dd>{adminSettings?.registration_mode ?? "first_user_then_invite"}</dd></div>
          <div><dt>Federation</dt><dd>{federation?.enabled ? "enabled" : "disabled"}</dd></div>
          <div><dt>Privacy default</dt><dd>{federation?.private_by_default === false ? "shared" : "local"}</dd></div>
          <div><dt>User role</dt><dd>{user.role}</dd></div>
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
        <dl className="settings-list">
          <div><dt>Open Food Facts</dt><dd>barcode lookup</dd></div>
          <div><dt>OCR</dt><dd>{featureDefaults.ocr_enabled === false ? "disabled" : "enabled"}</dd></div>
          <div><dt>AI</dt><dd>{aiStatus?.enabled ? aiStatus.provider_mode : "disabled"}</dd></div>
          {healthProviders.map((provider) => (
            <div key={provider.id}>
              <dt>{provider.display_name}</dt>
              <dd>{provider.enabled ? provider.status : "disabled"}</dd>
            </div>
          ))}
        </dl>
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
    </section>
  );
}
