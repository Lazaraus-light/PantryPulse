import "altcha";
import { Shield, Utensils } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { FormEvent } from "react";
import { StatusPill } from "../components/ui";
import type { AuthMode } from "../routes/routes";
import { API_BASE_URL, api } from "../services/api";
import type { FederationStatus, User } from "../types";
import { messageFor } from "../utils/format";

type AltchaWidgetElement = HTMLElement & {
  reset?: () => void;
};

const ALTCHA_CHALLENGE_URL = `${API_BASE_URL}/auth/altcha`;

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
  const [inviteToken, setInviteToken] = useState("");
  const [altchaPayload, setAltchaPayload] = useState("");
  const [busy, setBusy] = useState(false);
  const formRef = useRef<HTMLFormElement | null>(null);
  const altchaRef = useRef<AltchaWidgetElement | null>(null);

  useEffect(() => {
    setAltchaPayload("");
    if (mode !== "register") {
      return;
    }

    const widget = altchaRef.current;
    if (!widget) {
      return;
    }

    const syncPayload = () => {
      const formData = formRef.current ? new FormData(formRef.current) : null;
      const payload = formData?.get("altcha");
      setAltchaPayload(typeof payload === "string" ? payload : "");
    };
    const clearPayload = () => setAltchaPayload("");
    widget.addEventListener("verified", syncPayload);
    widget.addEventListener("expired", clearPayload);
    widget.addEventListener("error", clearPayload);

    return () => {
      widget.removeEventListener("verified", syncPayload);
      widget.removeEventListener("expired", clearPayload);
      widget.removeEventListener("error", clearPayload);
    };
  }, [mode]);

  async function submit(event: FormEvent) {
    event.preventDefault();
    const formData = new FormData(event.currentTarget as HTMLFormElement);
    const formAltcha = formData.get("altcha");
    const verifiedAltcha = typeof formAltcha === "string" ? formAltcha : altchaPayload;
    setBusy(true);
    setNotice("");
    try {
      const response =
        mode === "register"
          ? await api.register({
              email,
              display_name: displayName,
              password,
              altcha: verifiedAltcha,
              invite_token: inviteToken || null
            })
          : await api.login({ email, password });
      onAuth(response.token, response.user);
    } catch (error) {
      setNotice(messageFor(error));
      if (mode === "register") {
        altchaRef.current?.reset?.();
        setAltchaPayload("");
      }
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

        <form ref={formRef} onSubmit={submit} className="form-grid">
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
          {mode === "register" ? (
            <label>
              Invitation code
              <input
                value={inviteToken}
                onChange={(event) => setInviteToken(event.target.value)}
                autoComplete="off"
                placeholder="Required for new member accounts"
              />
            </label>
          ) : null}
          <label>
            Password
            <input value={password} onChange={(event) => setPassword(event.target.value)} type="password" autoComplete={mode === "register" ? "new-password" : "current-password"} required />
          </label>
          {mode === "register" ? (
            <div className="altcha-box">
              <altcha-widget
                ref={altchaRef}
                challenge={ALTCHA_CHALLENGE_URL}
                name="altcha"
                type="checkbox"
              />
            </div>
          ) : null}
          {notice ? <p className="notice">{notice}</p> : null}
          <button className="primary-button" disabled={busy || (mode === "register" && !altchaPayload.trim())} type="submit">
            <Shield size={18} />
            {mode === "register" ? "Create account" : "Log in"}
          </button>
        </form>
      </section>
    </main>
  );
}
