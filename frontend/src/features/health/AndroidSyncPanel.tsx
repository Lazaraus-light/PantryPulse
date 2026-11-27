import { HeartPulse, RefreshCw, Server, Smartphone } from "lucide-react";
import { useEffect, useState } from "react";
import type { ReactElement } from "react";
import { androidApp, onAndroidStatus, type AndroidSyncStatus } from "../../services/androidApp";
import { api } from "../../services/api";
import type { HealthConsentStatus } from "../../types";
import { confirmAction } from "../../utils/confirm";

type Busy = "enable" | "sync" | "disable" | "permissions" | null;

function describeLastSync(status: AndroidSyncStatus) {
  if (!status.lastSyncAt) {
    return "Not synced yet.";
  }
  return `Last synced ${new Date(status.lastSyncAt).toLocaleString()}.`;
}

/**
 * Health sync controls for the phone this page is running on. Only rendered
 * inside the PantryPulse Android app.
 */
export function AndroidSyncPanel({
  token,
  healthConsent = null,
  onChanged,
  onError
}: {
  token: string;
  /** Sync can only be turned on with health data consent. `null` while loading. */
  healthConsent?: HealthConsentStatus | null;
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [status, setStatus] = useState<AndroidSyncStatus | null>(null);
  const [busy, setBusy] = useState<Busy>(null);

  useEffect(() => {
    let active = true;
    androidApp
      .status()
      .then((next) => {
        if (active) setStatus(next);
      })
      .catch(onError);
    const unsubscribe = onAndroidStatus((next) => {
      if (active) setStatus(next);
    });
    return () => {
      active = false;
      unsubscribe();
    };
  }, []);

  async function run(kind: Busy, action: () => Promise<AndroidSyncStatus | void>, message?: string) {
    setBusy(kind);
    try {
      const next = await action();
      if (next) setStatus(next);
      if (message) await onChanged(message);
    } catch (error) {
      onError(error);
    } finally {
      setBusy(null);
    }
  }

  function enableSync() {
    if (!status) return;
    void run(
      "enable",
      async () => {
        const created = await api.createHealthBridgeToken(token, {
          provider_id: status.providerId,
          label: `${status.providerName} on Android`,
          expires_in_days: 365
        });
        return androidApp.enableSync(created.token, created.bridge_token.id);
      },
      "Health sync turned on for this phone."
    );
  }

  function disableSync() {
    if (!confirmAction("Turn off health sync on this phone?")) return;
    void run(
      "disable",
      async () => {
        const { tokenId } = await androidApp.disableSync();
        if (tokenId) {
          await api.revokeHealthBridgeToken(token, tokenId).catch(() => undefined);
        }
        return androidApp.status();
      },
      "Health sync turned off for this phone."
    );
  }

  if (!status) {
    return null;
  }

  const name = status.providerName;
  let body: ReactElement;
  if (status.availability === "not_installed" || status.availability === "needs_update") {
    body = (
      <>
        <p>
          {status.availability === "not_installed"
            ? `Install ${name} to share steps, workouts, sleep and weight with PantryPulse. Samsung Health, Fitbit, Garmin and others can send their data to it.`
            : `${name} needs an update before PantryPulse can use it.`}
        </p>
        <button className="primary-button" onClick={() => void run(null, () => androidApp.installHealthApp().then(() => undefined))} type="button">
          <HeartPulse size={18} />
          {status.availability === "not_installed" ? `Install ${name}` : `Update ${name}`}
        </button>
      </>
    );
  } else if (status.availability === "unsupported") {
    body = <p>{name} isn't available on this phone, so health data can't be synced from it.</p>;
  } else if (!status.paired && healthConsent && !healthConsent.consent) {
    body = (
      <>
        <p>Health sync needs your consent to process health data. Give consent on the Health screen, then come back here.</p>
        <button className="primary-button" onClick={() => (window.location.hash = "#/health")} type="button">
          <HeartPulse size={18} />
          Go to health data consent
        </button>
      </>
    );
  } else if (!status.paired) {
    body = (
      <>
        <p>Share steps, active calories, workouts, sleep, weight and body fat from {name} with PantryPulse. You choose what to allow on the next screen.</p>
        <button className="primary-button" disabled={busy !== null} onClick={enableSync} type="button">
          <HeartPulse size={18} />
          {busy === "enable" ? "Turning on…" : "Turn on health sync"}
        </button>
      </>
    );
  } else if (!status.permissions) {
    body = (
      <>
        <p>PantryPulse can't read your health data yet. Allow access in {name} to start syncing.</p>
        <button
          className="primary-button"
          disabled={busy !== null}
          onClick={() => void run("permissions", androidApp.requestPermissions)}
          type="button"
        >
          <HeartPulse size={18} />
          Allow access
        </button>
        <button className="secondary-button compact-button" disabled={busy !== null} onClick={disableSync} type="button">
          Turn off health sync
        </button>
      </>
    );
  } else {
    body = (
      <>
        <p>
          Health sync is on. {describeLastSync(status)}
          {status.background ? " It also syncs in the background every few hours." : " It syncs whenever you open the app."}
        </p>
        {status.lastError ? <p className="notice">{status.lastError}</p> : null}
        <button
          className="primary-button"
          disabled={busy !== null}
          onClick={() => void run("sync", androidApp.syncNow, "Health data synced.")}
          type="button"
        >
          <RefreshCw size={18} />
          {busy === "sync" ? "Syncing…" : "Sync now"}
        </button>
        <button className="secondary-button compact-button" disabled={busy !== null} onClick={disableSync} type="button">
          Turn off health sync
        </button>
      </>
    );
  }

  return (
    <section className="panel android-sync-panel" aria-label="This phone">
      <div className="section-heading">
        <h2>This phone</h2>
        <Smartphone size={20} />
      </div>
      {body}
      <div className="provider-row">
        <div>
          <strong>
            <Server size={14} /> {status.server.replace(/^https:\/\//, "")}
          </strong>
          <span>
            PantryPulse app {status.appVersion}
            {status.selfSigned ? " · home server" : ""}
          </span>
        </div>
        <button className="secondary-button compact-button" onClick={() => void run(null, () => androidApp.changeServer().then(() => undefined))} type="button">
          Change server
        </button>
      </div>
    </section>
  );
}
