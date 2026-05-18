import { RefreshCw, Shield, Utensils } from "lucide-react";
import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import { StatusPill } from "../components/ui";
import type { AuthMode } from "../routes/routes";
import { api } from "../services/api";
import type { CaptchaChallenge, FederationStatus, User } from "../types";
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
  const [inviteToken, setInviteToken] = useState("");
  const [captcha, setCaptcha] = useState<CaptchaChallenge | null>(null);
  const [captchaAnswer, setCaptchaAnswer] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (mode === "register") {
      void loadCaptcha();
    }
  }, [mode]);

  async function loadCaptcha() {
    try {
      setCaptcha(await api.captcha());
      setCaptchaAnswer("");
    } catch (error) {
      setNotice(messageFor(error));
    }
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setNotice("");
    try {
      const response =
        mode === "register"
          ? await api.register({
              email,
              display_name: displayName,
              password,
              captcha_token: captcha?.token,
              captcha_answer: captchaAnswer,
              invite_token: inviteToken || null
            })
          : await api.login({ email, password });
      onAuth(response.token, response.user);
    } catch (error) {
      setNotice(messageFor(error));
      if (mode === "register") {
        await loadCaptcha();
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
          {mode === "register" ? (
            <label>
              Invitation code
              <input value={inviteToken} onChange={(event) => setInviteToken(event.target.value)} autoComplete="off" />
            </label>
          ) : null}
          <label>
            Password
            <input value={password} onChange={(event) => setPassword(event.target.value)} type="password" autoComplete={mode === "register" ? "new-password" : "current-password"} required />
          </label>
          {mode === "register" ? (
            <div className="captcha-box">
              <label>
                Security check
                <input
                  value={captchaAnswer}
                  onChange={(event) => setCaptchaAnswer(event.target.value)}
                  inputMode="numeric"
                  placeholder={captcha?.question ?? "Loading challenge"}
                  required
                />
              </label>
              <button className="icon-button" onClick={() => void loadCaptcha()} type="button" aria-label="Refresh security check">
                <RefreshCw size={17} />
              </button>
            </div>
          ) : null}
          {notice ? <p className="notice">{notice}</p> : null}
          <button className="primary-button" disabled={busy || (mode === "register" && (!captcha || !captchaAnswer.trim()))} type="submit">
            <Shield size={18} />
            {mode === "register" ? "Create account" : "Log in"}
          </button>
        </form>
      </section>
    </main>
  );
}
