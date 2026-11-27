import { ShieldCheck } from "lucide-react";
import { useState } from "react";
import { androidApp, isAndroidApp } from "../../services/androidApp";
import { api } from "../../services/api";
import type { HealthConsentStatus } from "../../types";
import { confirmAction } from "../../utils/confirm";

export const HEALTH_CONSENT_GRACE_HOURS = 48;

export const WITHDRAW_CONSENT_WARNING =
  "By withdrawing consent, we are forced to remove the health data you have already registered. " +
  `It will be permanently deleted ${HEALTH_CONSENT_GRACE_HOURS} hours after you withdraw, and phone health sync stops right away. ` +
  `Give consent again within those ${HEALTH_CONSENT_GRACE_HOURS} hours to keep it.`;

function formatDateTime(value: string) {
  return new Date(value).toLocaleString();
}

/**
 * Gives or withdraws consent to processing health data. Without consent,
 * health data (activity, sleep, weight and other body measurements) can't be
 * registered, synced or viewed.
 */
export function HealthConsentCard({
  token,
  status,
  onStatusChange,
  onError
}: {
  token: string;
  status: HealthConsentStatus;
  onStatusChange: (status: HealthConsentStatus) => void | Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [agreed, setAgreed] = useState(false);
  const [busy, setBusy] = useState(false);

  async function update(consent: boolean) {
    setBusy(true);
    try {
      const next = await api.setHealthConsent(token, consent);
      if (!consent && isAndroidApp()) {
        // The server has already revoked the phone's sync token; clear it on the phone too.
        await androidApp.disableSync().catch(() => undefined);
      }
      setAgreed(false);
      await onStatusChange(next);
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  function withdraw() {
    if (confirmAction(`${WITHDRAW_CONSENT_WARNING}\n\nWithdraw consent?`)) {
      void update(false);
    }
  }

  return (
    <section className="panel" aria-label="Health data consent">
      <div className="section-heading">
        <h2>Health data consent</h2>
        <ShieldCheck size={20} />
      </div>

      {status.consent ? (
        <>
          <p>
            You consent to PantryPulse processing your health data
            {status.updated_at ? ` (since ${formatDateTime(status.updated_at)})` : ""}.
          </p>
          <p className="notice">{WITHDRAW_CONSENT_WARNING}</p>
          <button className="secondary-button settings-action" disabled={busy} onClick={withdraw} type="button">
            Withdraw consent
          </button>
        </>
      ) : (
        <>
          <p>
            PantryPulse needs your consent before you can register health data: steps, workouts, sleep, weight, body
            fat and other body measurements, whether entered here or synced from your phone. It is stored encrypted and
            used only to show your health and progress in PantryPulse.
          </p>
          {status.purge_after ? (
            <p className="notice">
              You withdrew consent. The health data you registered will be permanently deleted on{" "}
              {formatDateTime(status.purge_after)}. Give consent again before then to keep it.
            </p>
          ) : null}
          {!status.purge_after && status.purged_at ? (
            <p>Health data registered before you withdrew consent was deleted on {formatDateTime(status.purged_at)}.</p>
          ) : null}
          <label className="checkbox-row">
            <input checked={agreed} onChange={(event) => setAgreed(event.target.checked)} type="checkbox" />
            I consent to PantryPulse processing my health data as described above.
          </label>
          <button className="primary-button" disabled={!agreed || busy} onClick={() => void update(true)} type="button">
            Give consent
          </button>
        </>
      )}
    </section>
  );
}
