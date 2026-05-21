use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, str::FromStr};

use crate::config::Config;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthSample {
    pub kind: HealthSampleKind,
    pub value: f64,
    pub unit: String,
    pub recorded_at: DateTime<Utc>,
    pub source_sample_id: Option<String>,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HealthSampleKind {
    Steps,
    WorkoutMinutes,
    Weight,
    CaloriesBurned,
    SleepMinutes,
    BodyFatPercent,
}

impl HealthSampleKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Steps => "steps",
            Self::WorkoutMinutes => "workout_minutes",
            Self::Weight => "weight",
            Self::CaloriesBurned => "calories_burned",
            Self::SleepMinutes => "sleep_minutes",
            Self::BodyFatPercent => "body_fat_percent",
        }
    }
}

impl FromStr for HealthSampleKind {
    type Err = HealthProviderError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_lowercase().as_str() {
            "steps" => Ok(Self::Steps),
            "workout_minutes" | "workout" => Ok(Self::WorkoutMinutes),
            "weight" | "weight_kg" => Ok(Self::Weight),
            "calories_burned" => Ok(Self::CaloriesBurned),
            "sleep_minutes" | "sleep" => Ok(Self::SleepMinutes),
            "body_fat_percent" | "body_composition" => Ok(Self::BodyFatPercent),
            _ => Err(HealthProviderError::UnsupportedSampleKind(value.to_string())),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct HealthProviderDescriptor {
    pub id: &'static str,
    pub display_name: &'static str,
    pub enabled: bool,
    pub configured: bool,
    pub connection_mode: &'static str,
    pub supports_sync: bool,
    pub capabilities: Vec<&'static str>,
    pub privacy_note: &'static str,
}

#[async_trait]
pub trait HealthProvider: Send + Sync {
    fn descriptor(&self) -> HealthProviderDescriptor;

    async fn sync_since(
        &self,
        since: DateTime<Utc>,
    ) -> Result<Vec<HealthSample>, HealthProviderError>;
}

#[derive(Debug, thiserror::Error)]
#[allow(dead_code)]
pub enum HealthProviderError {
    #[error("provider is disabled")]
    Disabled,
    #[error("provider authentication failed")]
    Unauthorized,
    #[error("provider does not support direct backend sync")]
    DirectSyncUnsupported,
    #[error("unsupported health sample kind: {0}")]
    UnsupportedSampleKind(String),
    #[error("provider sync failed: {0}")]
    SyncFailed(String),
}

pub struct MockHealthProvider;

#[async_trait]
impl HealthProvider for MockHealthProvider {
    fn descriptor(&self) -> HealthProviderDescriptor {
        HealthProviderDescriptor {
            id: "mock",
            display_name: "Mock Provider",
            enabled: true,
            configured: true,
            connection_mode: "local_mock",
            supports_sync: true,
            capabilities: vec![
                "steps",
                "workout_minutes",
                "weight",
                "calories_burned",
                "sleep_minutes",
            ],
            privacy_note: "Generates local test samples without external network access.",
        }
    }

    async fn sync_since(
        &self,
        _since: DateTime<Utc>,
    ) -> Result<Vec<HealthSample>, HealthProviderError> {
        let now = Utc::now();
        let day = now.date_naive();
        let at = day
            .and_hms_opt(12, 0, 0)
            .ok_or_else(|| HealthProviderError::SyncFailed("invalid mock date".to_string()))?
            .and_utc();

        Ok(vec![
            sample("steps", HealthSampleKind::Steps, 8420.0, "count", at.clone()),
            sample(
                "calories",
                HealthSampleKind::CaloriesBurned,
                520.0,
                "kcal",
                at.clone() + Duration::minutes(15),
            ),
            sample(
                "workout",
                HealthSampleKind::WorkoutMinutes,
                42.0,
                "min",
                at.clone() + Duration::minutes(30),
            ),
            sample(
                "sleep",
                HealthSampleKind::SleepMinutes,
                430.0,
                "min",
                at.clone() - Duration::hours(8),
            ),
            sample(
                "weight",
                HealthSampleKind::Weight,
                82.4,
                "kg",
                at - Duration::hours(10),
            ),
        ])
    }
}

pub struct BridgeOnlyProvider {
    descriptor: HealthProviderDescriptor,
}

impl BridgeOnlyProvider {
    pub fn new(descriptor: HealthProviderDescriptor) -> Self {
        Self { descriptor }
    }
}

#[async_trait]
impl HealthProvider for BridgeOnlyProvider {
    fn descriptor(&self) -> HealthProviderDescriptor {
        self.descriptor.clone()
    }

    async fn sync_since(
        &self,
        _since: DateTime<Utc>,
    ) -> Result<Vec<HealthSample>, HealthProviderError> {
        Err(HealthProviderError::DirectSyncUnsupported)
    }
}

pub fn provider_descriptors(config: &Config) -> Vec<HealthProviderDescriptor> {
    vec![
        MockHealthProvider.descriptor(),
        HealthProviderDescriptor {
            id: "health_connect",
            display_name: "Health Connect",
            enabled: config.features.health_connect_enabled,
            configured: false,
            connection_mode: "mobile_bridge",
            supports_sync: false,
            capabilities: vec![
                "steps",
                "workout_minutes",
                "weight",
                "calories_burned",
                "sleep_minutes",
                "body_fat_percent",
            ],
            privacy_note: "Requires an Android bridge or export flow; raw samples remain local until imported.",
        },
        HealthProviderDescriptor {
            id: "samsung_health",
            display_name: "Samsung Health",
            enabled: config.features.samsung_health_enabled,
            configured: false,
            connection_mode: "android_bridge",
            supports_sync: false,
            capabilities: vec![
                "steps",
                "workout_minutes",
                "weight",
                "calories_burned",
                "sleep_minutes",
                "body_fat_percent",
            ],
            privacy_note: "Requires the Android Samsung Health bridge; selected samples are uploaded only after user permission.",
        },
        HealthProviderDescriptor {
            id: "apple_health",
            display_name: "Apple Health",
            enabled: config.features.apple_health_enabled,
            configured: false,
            connection_mode: "ios_bridge",
            supports_sync: false,
            capabilities: vec![
                "steps",
                "workout_minutes",
                "weight",
                "calories_burned",
                "sleep_minutes",
                "body_fat_percent",
            ],
            privacy_note: "Requires the native iOS HealthKit bridge; selected samples are uploaded only after user permission.",
        },
        HealthProviderDescriptor {
            id: "garmin",
            display_name: "Garmin",
            enabled: config.features.garmin_enabled,
            configured: false,
            connection_mode: "oauth_pending",
            supports_sync: false,
            capabilities: vec![
                "steps",
                "workout_minutes",
                "weight",
                "calories_burned",
                "sleep_minutes",
            ],
            privacy_note: "Adapter slot is present; OAuth/token storage is not enabled yet.",
        },
    ]
}

pub fn provider_by_id(config: &Config, provider_id: &str) -> Option<Box<dyn HealthProvider>> {
    match provider_id {
        "mock" => Some(Box::new(MockHealthProvider)),
        "health_connect" => provider_descriptors(config)
            .into_iter()
            .find(|provider| provider.id == "health_connect")
            .map(BridgeOnlyProvider::new)
            .map(|provider| Box::new(provider) as Box<dyn HealthProvider>),
        "samsung_health" => provider_descriptors(config)
            .into_iter()
            .find(|provider| provider.id == "samsung_health")
            .map(BridgeOnlyProvider::new)
            .map(|provider| Box::new(provider) as Box<dyn HealthProvider>),
        "apple_health" => provider_descriptors(config)
            .into_iter()
            .find(|provider| provider.id == "apple_health")
            .map(BridgeOnlyProvider::new)
            .map(|provider| Box::new(provider) as Box<dyn HealthProvider>),
        "garmin" => provider_descriptors(config)
            .into_iter()
            .find(|provider| provider.id == "garmin")
            .map(BridgeOnlyProvider::new)
            .map(|provider| Box::new(provider) as Box<dyn HealthProvider>),
        _ => None,
    }
}

fn sample(
    source_suffix: &str,
    kind: HealthSampleKind,
    value: f64,
    unit: &str,
    recorded_at: DateTime<Utc>,
) -> HealthSample {
    HealthSample {
        kind,
        value,
        unit: unit.to_string(),
        recorded_at,
        source_sample_id: Some(format!(
            "mock:{}:{}",
            source_suffix,
            recorded_at.date_naive()
        )),
        metadata: BTreeMap::new(),
    }
}
