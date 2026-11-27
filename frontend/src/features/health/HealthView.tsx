import { useState } from "react";
import type { FormEvent } from "react";
import { api } from "../../services/api";
import type { DailyHealthResponse, Goal, HealthConsentStatus, HealthProvider, HealthSample, User } from "../../types";
import { HealthConsentCard } from "./HealthConsentCard";
import { HealthEntriesPanel } from "./HealthEntriesPanel";
import { HealthManualLogPanel } from "./HealthManualLogPanel";
import { HealthProviderConnectionPrompt } from "./HealthProviderConnectionPrompt";
import { HealthSummaryCards } from "./HealthSummaryCards";
import { HealthTrendsPanel } from "./HealthTrendsPanel";
import {
  defaultUnitForManualMode,
  isProfileMetricKind,
  localDateTimeInputValue,
  normalizedWeightKg,
  samplePayloads,
  type HealthPreset,
  type ManualHealthMode
} from "./healthManual";

export function HealthView({
  token,
  goal,
  healthDaily,
  isAdmin,
  providers,
  onChanged,
  onUserSaved,
  onError,
  user,
  healthConsent,
  onHealthConsentChange
}: {
  token: string;
  goal: Goal;
  healthDaily: DailyHealthResponse;
  isAdmin: boolean;
  providers: HealthProvider[];
  onChanged: (message: string) => Promise<void>;
  onUserSaved: (user: User) => void;
  onError: (error: unknown) => void;
  user: User;
  /** `null` while loading. Without consent only the consent card is shown. */
  healthConsent?: HealthConsentStatus | null;
  onHealthConsentChange?: (status: HealthConsentStatus) => void | Promise<void>;
}) {
  const [mode, setMode] = useState<ManualHealthMode>("walk");
  const [activityType, setActivityType] = useState("walking");
  const [recordedAt, setRecordedAt] = useState(() => localDateTimeInputValue());
  const [durationMinutes, setDurationMinutes] = useState("");
  const [steps, setSteps] = useState("");
  const [calories, setCalories] = useState("");
  const [distance, setDistance] = useState("");
  const [distanceUnit, setDistanceUnit] = useState("km");
  const [notes, setNotes] = useState("");
  const [value, setValue] = useState("");
  const [unit, setUnit] = useState("min");
  const [providerId, setProviderId] = useState("manual");
  const [updateProfileMetric, setUpdateProfileMetric] = useState(false);
  const [profileSampleBusyId, setProfileSampleBusyId] = useState("");
  const [busy, setBusy] = useState(false);
  const sampleProviderOptions = isAdmin ? providers : providers.filter((provider) => provider.id !== "mock");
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

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setBusy(true);
    try {
      const samples = samplePayloads({
        activityType,
        calories,
        distance,
        distanceUnit,
        durationMinutes,
        mode,
        notes,
        providerId,
        recordedAt,
        steps,
        unit,
        value
      });
      for (const sample of samples) {
        await api.createHealthSample(token, sample);
      }
      if (updateProfileMetric && isProfileMetricKind(mode)) {
        const updated = await updateUserProfileMetric(mode, Number(value), unit);
        onUserSaved(updated);
      }
      clearManualValues();
      const profileText = updateProfileMetric && isProfileMetricKind(mode) ? " Profile updated." : "";
      await onChanged(`${samples.length > 1 ? "Health samples saved." : "Health sample saved."}${profileText}`);
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
    }
  }

  if (healthConsent && !healthConsent.consent) {
    return (
      <section className="view-stack">
        <HealthConsentCard
          token={token}
          status={healthConsent}
          onStatusChange={(next) => onHealthConsentChange?.(next)}
          onError={onError}
        />
      </section>
    );
  }

  return (
    <section className="view-stack">
      <HealthSummaryCards totals={healthDaily.totals} />

      <HealthTrendsPanel
        goal={goal}
        refreshKey={`${healthDaily.date}-${healthDaily.samples.length}`}
        token={token}
        user={user}
        onError={onError}
      />

      <HealthProviderConnectionPrompt providers={providers} />

      <HealthManualLogPanel
        activityType={activityType}
        busy={busy}
        calories={calories}
        canSyncMock={canSyncMock}
        distance={distance}
        distanceUnit={distanceUnit}
        durationMinutes={durationMinutes}
        mode={mode}
        notes={notes}
        providerId={providerId}
        recordedAt={recordedAt}
        sampleProviderOptions={sampleProviderOptions}
        steps={steps}
        unit={unit}
        updateProfileMetric={updateProfileMetric}
        value={value}
        onActivityTypeChange={setActivityType}
        onApplyPreset={applyHealthPreset}
        onCaloriesChange={setCalories}
        onDistanceChange={setDistance}
        onDistanceUnitChange={setDistanceUnit}
        onDurationMinutesChange={setDurationMinutes}
        onModeChange={changeMode}
        onNotesChange={setNotes}
        onProviderIdChange={setProviderId}
        onRecordedAtChange={setRecordedAt}
        onStepsChange={setSteps}
        onSubmit={submit}
        onSyncMock={syncMock}
        onUnitChange={setUnit}
        onUpdateProfileMetricChange={setUpdateProfileMetric}
        onValueChange={setValue}
      />

      <HealthEntriesPanel
        busy={busy}
        date={healthDaily.date}
        samples={healthDaily.samples}
        onUseProfileMetric={useSampleAsProfileMetric}
        profileSampleBusyId={profileSampleBusyId}
      />
    </section>
  );

  function changeMode(nextMode: ManualHealthMode) {
    setMode(nextMode);
    setUnit(defaultUnitForManualMode(nextMode));
    if (nextMode === "walk") {
      setActivityType("walking");
    }
    if (!isProfileMetricKind(nextMode)) {
      setUpdateProfileMetric(false);
    }
  }

  function clearManualValues() {
    setRecordedAt(localDateTimeInputValue());
    setDurationMinutes("");
    setSteps("");
    setCalories("");
    setDistance("");
    setNotes("");
    setValue("");
    setUpdateProfileMetric(false);
  }

  function applyHealthPreset(preset: HealthPreset) {
    setRecordedAt(localDateTimeInputValue());
    setSteps("");
    setCalories("");
    setDistance("");
    setNotes("");
    setUpdateProfileMetric(false);
    if (preset === "walk") {
      setMode("walk");
      setActivityType("walking");
      setDurationMinutes("30");
      setUnit("min");
      setValue("");
      return;
    }
    if (preset === "strength") {
      setMode("workout");
      setActivityType("traditional_strength_training");
      setDurationMinutes("45");
      setUnit("min");
      setValue("");
      return;
    }
    if (preset === "weight") {
      setMode("weight");
      setDurationMinutes("");
      setUnit("kg");
      setValue(user.weight_kg ? String(user.weight_kg) : "");
      setUpdateProfileMetric(true);
      return;
    }
    setMode("sleep_minutes");
    setDurationMinutes("");
    setUnit("min");
    setValue("480");
  }

  async function useSampleAsProfileMetric(sample: HealthSample) {
    setProfileSampleBusyId(sample.id);
    try {
      const updated = await updateUserProfileMetric(sample.kind, sample.value, sample.unit);
      onUserSaved(updated);
      await onChanged(`${sample.kind === "weight" ? "Weight" : "Body fat"} profile metric updated.`);
    } catch (error) {
      onError(error);
    } finally {
      setProfileSampleBusyId("");
    }
  }

  function updateUserProfileMetric(kind: string, sampleValue: number, sampleUnit: string) {
    return api.updateProfile(token, {
      display_name: user.display_name,
      weight_kg: kind === "weight" ? normalizedWeightKg(sampleValue, sampleUnit) : user.weight_kg ?? null,
      height_cm: user.height_cm ?? null,
      body_fat_percent: kind === "body_fat_percent" ? sampleValue : user.body_fat_percent ?? null,
      birth_year: user.birth_year ?? null,
      sex_for_bmr: user.sex_for_bmr ?? null
    });
  }
}
