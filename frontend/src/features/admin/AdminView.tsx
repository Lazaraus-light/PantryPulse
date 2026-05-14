import { Settings, Shield } from "lucide-react";
import type { AdminSettings, FederationStatus, User } from "../../types";

export function AdminView({
  user,
  adminSettings,
  federation
}: {
  user: User;
  adminSettings: AdminSettings | null;
  federation: FederationStatus | null;
}) {
  if (user.role !== "admin") {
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
          <div><dt>Registration</dt><dd>{adminSettings?.registration_mode ?? "first_user_then_invite"}</dd></div>
          <div><dt>Public registration</dt><dd>{String(adminSettings?.allow_public_registration ?? false)}</dd></div>
          <div><dt>Federation</dt><dd>{String(federation?.enabled ?? false)}</dd></div>
        </dl>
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
