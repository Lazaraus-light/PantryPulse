import { Shield, Utensils } from "lucide-react";
import { useState } from "react";
import type { FormEvent } from "react";
import { StatusPill } from "../components/ui";
import type { AuthMode } from "../routes/routes";
import { api } from "../services/api";
import type { FederationStatus, User } from "../types";
import { messageFor } from "../utils/format";

export function AuthScreen({
  serverStatus,
  federation,
  onAuth,
  notice,
  setNotice
}: {
  serverStatus: string;
  federation: FederationStatus | null;
  onAuth: (token: string, user: User) => void;
  notice: string;
  setNotice: (notice: string) => void;
}) {
  const [mode, setMode] = useState<AuthMode>("register");
  const [email, setEmail] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setNotice("");
    try {
      const response =
        mode === "register"
          ? await api.register({ email, display_name: displayName, password })
          : await api.login({ email, password });
      onAuth(response.token, response.user);
    } catch (error) {
      setNotice(messageFor(error));
    } finally {
      setBusy(false);
    }
  }

  return (
    <main className="auth-layout">
      <section className="auth-panel">
        <div className="brand-row">
          <div className="brand-mark">
            <Utensils size={24} />
          </div>
          <div>
            <p className="eyebrow">PantryPulse</p>
            <h1>Private food logging</h1>
          </div>
        </div>

        <div className="privacy-strip">
          <StatusPill label={serverStatus} tone={serverStatus === "online" ? "good" : "warn"} />
          <StatusPill label={federation?.enabled ? "federation on" : "federation off"} tone="neutral" />
        </div>

        <div className="segmented">
          <button className={mode === "register" ? "active" : ""} onClick={() => setMode("register")} type="button">
            User registration
          </button>
          <button className={mode === "login" ? "active" : ""} onClick={() => setMode("login")} type="button">
            Log in
          </button>
        </div>

        <form onSubmit={submit} className="form-grid">
          <label>
            Email
            <input value={email} onChange={(event) => setEmail(event.target.value)} type="email" autoComplete="email" required />
          </label>
          {mode === "register" ? (
            <label>
              Display name
              <input value={displayName} onChange={(event) => setDisplayName(event.target.value)} autoComplete="name" required />
            </label>
          ) : null}
          <label>
            Password
            <input value={password} onChange={(event) => setPassword(event.target.value)} type="password" autoComplete={mode === "register" ? "new-password" : "current-password"} required />
          </label>
          {notice ? <p className="notice">{notice}</p> : null}
          <button className="primary-button" disabled={busy} type="submit">
            <Shield size={18} />
            {mode === "register" ? "Create account" : "Log in"}
          </button>
        </form>
      </section>
    </main>
  );
}
