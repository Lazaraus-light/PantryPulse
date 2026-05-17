import { Clipboard, Settings, Shield } from "lucide-react";
import type { AdminProviderStatus, AdminSettings, FederationStatus, User } from "../../types";
import { ProviderStatusList } from "../status/ProviderStatusList";

export function AdminView({
  user,
  adminSettings,
  adminProviderStatus,
  federation
}: {
  user: User;
  adminSettings: AdminSettings | null;
  adminProviderStatus: AdminProviderStatus[];
  federation: FederationStatus | null;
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
          <h2>Runtime settings</h2>
          <Settings size={20} />
        </div>
        <dl className="settings-list">
          <div><dt>Mode</dt><dd>{adminSettings?.app_mode ?? "local"}</dd></div>
          <div><dt>Registration</dt><dd>{formatRegistration(adminSettings)}</dd></div>
          <div><dt>Public registration</dt><dd>{String(adminSettings?.allow_public_registration ?? false)}</dd></div>
          <div><dt>Federation</dt><dd>{String(federation?.enabled ?? false)}</dd></div>
        </dl>
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Provider status</h2>
          <Clipboard size={20} />
        </div>
        <ProviderStatusList adminProviders={adminProviderStatus} mode="admin" />
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Privacy guardrails</h2>
          <Shield size={20} />
        </div>
        <ul className="plain-list">
          {federation?.never_shared_automatically.map((item) => (
            <li key={item}>{item.replace(/_/g, " ")}</li>
          ))}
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
    return "First account, then invite only";
  }
  return adminSettings?.registration_mode ?? "User registration";
}
