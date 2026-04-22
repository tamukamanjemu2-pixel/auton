//! Configuration loading for `muka.toml` and legacy `robot.toml`.

use std::collections::BTreeMap;
use std::fmt::{Display, Formatter};
use std::fs;
use std::path::Path;

use serde::Deserialize;

/// Parsed top-level project configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct ProjectConfig {
    /// Project metadata used by the CLI.
    pub project: ProjectMetadata,
    /// Target board and platform selection.
    pub target: TargetConfig,
    /// Runtime mode selection.
    #[serde(default)]
    pub runtime: RuntimeConfig,
    /// Simulator-specific settings.
    #[serde(default)]
    pub simulation: SimulationConfig,
    /// Device graph for the application.
    #[serde(default)]
    pub robot: RobotConfig,
}

impl ProjectConfig {
    /// Loads a project configuration from disk.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        load_toml(path)
    }

    /// Returns a copy of the project config with a different runtime mode.
    pub fn with_runtime_mode(&self, mode: RuntimeMode) -> Self {
        let mut cloned = self.clone();
        cloned.runtime.mode = mode;
        cloned
    }
}

/// Project metadata.
#[derive(Debug, Clone, Deserialize)]
pub struct ProjectMetadata {
    /// Human-readable project name.
    pub name: String,
}

/// Target board configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct TargetConfig {
    /// Platform family to build against.
    pub platform: PlatformKind,
    /// Concrete board identifier.
    pub board: String,
}

/// Runtime configuration for the project.
#[derive(Debug, Clone, Deserialize)]
pub struct RuntimeConfig {
    /// Runtime mode used for `muka run`.
    #[serde(default)]
    pub mode: RuntimeMode,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            mode: RuntimeMode::Simulation,
        }
    }
}

/// Basic simulation configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct SimulationConfig {
    /// Delay between CLI demo steps.
    #[serde(default = "default_step_delay_ms")]
    pub step_delay_ms: u64,
    /// Lightweight synthetic noise applied to simulated sensor readings.
    #[serde(default = "default_noise_level")]
    pub noise_level: f32,
}

impl Default for SimulationConfig {
    fn default() -> Self {
        Self {
            step_delay_ms: default_step_delay_ms(),
            noise_level: default_noise_level(),
        }
    }
}

fn default_step_delay_ms() -> u64 {
    120
}

fn default_noise_level() -> f32 {
    0.02
}

/// Supported platform families.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PlatformKind {
    Esp32,
    RaspberryPi,
    Arduino,
    Simulation,
}

impl Display for PlatformKind {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let value = match self {
            Self::Esp32 => "esp32",
            Self::RaspberryPi => "raspberry-pi",
            Self::Arduino => "arduino",
            Self::Simulation => "simulation",
        };

        write!(f, "{value}")
    }
}

/// Supported runtime modes.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum RuntimeMode {
    Hardware,
    Simulation,
}

impl Default for RuntimeMode {
    fn default() -> Self {
        Self::Simulation
    }
}

impl Display for RuntimeMode {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let value = match self {
            Self::Hardware => "hardware",
            Self::Simulation => "simulation",
        };

        write!(f, "{value}")
    }
}

/// Parsed robot configuration.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct RobotConfig {
    /// Configured motors keyed by developer-defined name.
    #[serde(default)]
    pub motors: BTreeMap<String, MotorConfig>,
    /// Configured sensors keyed by developer-defined name.
    #[serde(default)]
    pub sensors: BTreeMap<String, SensorConfig>,
}

impl RobotConfig {
    /// Loads a legacy robot configuration from disk.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        load_toml(path)
    }
}

/// Motor configuration for the MVP.
#[derive(Debug, Clone, Deserialize)]
pub struct MotorConfig {
    /// Driver type identifier.
    #[serde(rename = "type")]
    pub driver_type: String,
    /// Pin used by the motor output.
    pub pin: u8,
}

/// Sensor configuration for the MVP.
#[derive(Debug, Clone, Deserialize)]
pub struct SensorConfig {
    /// Sensor type identifier.
    #[serde(rename = "type")]
    pub sensor_type: String,
    /// Named bus used by the sensor.
    pub bus: String,
}

fn load_toml<T>(path: impl AsRef<Path>) -> Result<T, ConfigError>
where
    T: for<'de> Deserialize<'de>,
{
    let path = path.as_ref();
    let raw = fs::read_to_string(path).map_err(|source| ConfigError::Io {
        path: path.display().to_string(),
        source,
    })?;

    toml::from_str(&raw).map_err(|source| ConfigError::Parse {
        path: path.display().to_string(),
        source,
    })
}

/// Errors raised while parsing configuration files.
#[derive(Debug)]
pub enum ConfigError {
    Io {
        path: String,
        source: std::io::Error,
    },
    Parse {
        path: String,
        source: toml::de::Error,
    },
}

impl Display for ConfigError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(f, "failed to read configuration at {path}: {source}")
            }
            Self::Parse { path, source } => {
                write!(f, "failed to parse configuration at {path}: {source}")
            }
        }
    }
}

impl std::error::Error for ConfigError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Parse { source, .. } => Some(source),
        }
    }
}
