import { Activity, Plus } from "lucide-react";
import { useState } from "react";
import type { FormEvent } from "react";
import { MetricCard } from "../../components/ui";
import { api } from "../../services/api";
import type { DailyHealthResponse, HealthProvider } from "../../types";
import { defaultUnitForKind, formatTime, round } from "../../utils/format";

export function HealthView({
  token,
  healthDaily,
  isAdmin,
  providers,
  onChanged,
  onError
}: {
  token: string;
  healthDaily: DailyHealthResponse;
  isAdmin: boolean;
  providers: HealthProvider[];
  onChanged: (message: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [kind, setKind] = useState("steps");
  const [value, setValue] = useState(8000);
  const [unit, setUnit] = useState("count");
  const [providerId, setProviderId] = useState("manual");
  const [busy, setBusy] = useState(false);
  const sampleProviderOptions = isAdmin ? providers : providers.filter((provider) => provider.id !== "mock");
  const connectionProviders = providers.filter((provider) => provider.id !== "mock");
  const canSyncMock = isAdmin && providers.some((provider) => provider.id === "mock" && provider.supports_sync);

  async function syncMock() {
    setBusy(true);
    try {
      const result = await api.syncHealthProvider(token, "mock");
      await onChanged(`Mock sync added ${result.inserted} samples.`);
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    try {
      await api.createHealthSample(token, {
        provider_id: providerId,
        kind,
        value: Number(value),
        unit
      });
      await onChanged("Health sample saved.");
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="view-stack">
      <div className="macro-grid">
        <MetricCard label="Steps" value={healthDaily.totals.steps} unit="steps" />
        <MetricCard label="Burned" value={healthDaily.totals.calories_burned} unit="kcal" />
        <MetricCard label="Workout" value={healthDaily.totals.workout_minutes} unit="min" />
        <MetricCard label="Sleep" value={healthDaily.totals.sleep_minutes} unit="min" />
      </div>

      <section className="panel">
        <div className="section-heading">
          <h2>Connections</h2>
          <span>{connectionProviders.length} providers</span>
        </div>
        <div className="provider-grid">
          {connectionProviders.map((provider) => {
            const connected = provider.status === "connected" || Boolean(provider.last_synced_at);
            return (
              <article className="provider-row" key={provider.id}>
                <div>
                  <strong>{provider.display_name}</strong>
                  <span>{provider.display_name} is {connected ? "connected" : "not connected"}.</span>
                </div>
              </article>
            );
          })}
        </div>
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Add sample</h2>
          {canSyncMock ? (
            <button className="text-button inline" disabled={busy} onClick={syncMock} type="button">
              Sync demo data
            </button>
          ) : (
            <Activity size={20} />
          )}
        </div>
        <form className="form-grid" onSubmit={submit}>
          <div className="number-grid">
            <label>
              Kind
              <select value={kind} onChange={(event) => {
                const nextKind = event.target.value;
                setKind(nextKind);
                setUnit(defaultUnitForKind(nextKind));
              }}>
                <option value="steps">Steps</option>
                <option value="calories_burned">Calories burned</option>
                <option value="workout_minutes">Workout minutes</option>
                <option value="sleep_minutes">Sleep minutes</option>
                <option value="weight">Weight</option>
                <option value="body_fat_percent">Body fat</option>
              </select>
            </label>
            <label>
              Provider
              <select value={providerId} onChange={(event) => setProviderId(event.target.value)}>
                <option value="manual">Manual</option>
                {sampleProviderOptions.map((provider) => (
                  <option key={provider.id} value={provider.id}>
                    {provider.display_name}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Value
              <input value={value} onChange={(event) => setValue(Number(event.target.value))} type="number" min="0" step="0.1" />
            </label>
            <label>
              Unit
              <input value={unit} onChange={(event) => setUnit(event.target.value)} />
            </label>
          </div>
          <button className="primary-button" disabled={busy} type="submit">
            <Plus size={18} />
            Save sample
          </button>
        </form>
      </section>

      <section className="panel">
        <div className="section-heading">
          <h2>Samples</h2>
          <span>{healthDaily.date}</span>
        </div>
        <div className="meal-list">
          {healthDaily.samples.length === 0 ? (
            <p className="empty-state">No health samples for today.</p>
          ) : (
            healthDaily.samples.map((sample) => (
              <article className="meal-row" key={sample.id}>
                <div>
                  <strong>{sample.kind.replace(/_/g, " ")}</strong>
                  <span>{sample.provider_id} · {formatTime(sample.recorded_at)}</span>
                </div>
                <div className="meal-macros">
                  <strong>{round(sample.value)} {sample.unit}</strong>
                </div>
              </article>
            ))
          )}
        </div>
      </section>
    </section>
  );
}
