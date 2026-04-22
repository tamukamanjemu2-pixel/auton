//! Core runtime abstractions for `auton`.

use std::collections::HashMap;
use std::fmt::{Display, Formatter};
use std::path::Path;
use std::sync::{Arc, Mutex};

use auton_config::{
    ConfigError, PlatformKind, ProjectConfig, ProjectMetadata, RobotConfig, RuntimeConfig,
    RuntimeMode, SimulationConfig, TargetConfig,
};
use auton_hal::{DeviceSet, MotorDevice, SensorDevice};

/// A configured robot runtime with named device registries.
pub struct Robot {
    project: String,
    platform: PlatformKind,
    runtime: RuntimeMode,
    motors: HashMap<String, Arc<Mutex<Box<dyn MotorDevice>>>>,
    sensors: HashMap<String, Arc<dyn SensorDevice>>,
}

impl Robot {
    /// Loads a legacy robot from a `robot.toml` configuration file.
    pub fn from_config(path: impl AsRef<Path>) -> Result<Self, RobotError> {
        let config = RobotConfig::from_file(path).map_err(RobotError::Config)?;
        Self::from_robot_config(&config)
    }

    /// Loads a robot from a `muka.toml` project file.
    pub fn from_project(path: impl AsRef<Path>) -> Result<Self, RobotError> {
        let project = ProjectConfig::from_file(path).map_err(RobotError::Config)?;
        Self::from_project_config(&project)
    }

    /// Builds a legacy ESP32-backed robot from an already parsed device config.
    pub fn from_robot_config(config: &RobotConfig) -> Result<Self, RobotError> {
        let project = ProjectConfig {
            project: ProjectMetadata {
                name: "legacy-robot".to_string(),
            },
            target: TargetConfig {
                platform: PlatformKind::Esp32,
                board: "esp32-devkit-v1".to_string(),
            },
            runtime: RuntimeConfig {
                mode: RuntimeMode::Hardware,
            },
            simulation: SimulationConfig::default(),
            robot: config.clone(),
        };

        Self::from_project_config(&project)
    }

    /// Builds a robot from an already parsed project configuration.
    pub fn from_project_config(project: &ProjectConfig) -> Result<Self, RobotError> {
        let devices = build_devices(project)?;
        Self::from_device_set(
            project.project.name.clone(),
            project.target.platform,
            project.runtime.mode,
            devices,
        )
    }

    fn from_device_set(
        project: String,
        platform: PlatformKind,
        runtime: RuntimeMode,
        devices: DeviceSet,
    ) -> Result<Self, RobotError> {
        let (motors, sensors) = devices.into_parts();

        Ok(Self {
            project,
            platform,
            runtime,
            motors: motors
                .into_iter()
                .map(|(name, device)| (name, Arc::new(Mutex::new(device))))
                .collect(),
            sensors: sensors
                .into_iter()
                .map(|(name, device)| (name, Arc::from(device)))
                .collect(),
        })
    }

    /// Returns the configured project name.
    pub fn project_name(&self) -> &str {
        &self.project
    }

    /// Returns the active platform family.
    pub fn platform(&self) -> PlatformKind {
        self.platform
    }

    /// Returns the active runtime mode.
    pub fn runtime(&self) -> RuntimeMode {
        self.runtime
    }

    /// Returns a named motor handle.
    pub fn motor(&self, name: &str) -> Result<MotorHandle, RobotError> {
        self.motors
            .get(name)
            .cloned()
            .map(MotorHandle::new)
            .ok_or_else(|| RobotError::MissingMotor(name.to_string()))
    }

    /// Returns a named sensor handle.
    pub fn sensor(&self, name: &str) -> Result<SensorHandle, RobotError> {
        self.sensors
            .get(name)
            .cloned()
            .map(SensorHandle::new)
            .ok_or_else(|| RobotError::MissingSensor(name.to_string()))
    }
}

/// A clonable handle to a motor in the robot registry.
#[derive(Clone)]
pub struct MotorHandle {
    device: Arc<Mutex<Box<dyn MotorDevice>>>,
}

impl MotorHandle {
    fn new(device: Arc<Mutex<Box<dyn MotorDevice>>>) -> Self {
        Self { device }
    }

    /// Drives the motor forward.
    pub fn forward(&self, speed: f32) -> Result<(), RobotError> {
        self.set_speed(speed.abs())
    }

    /// Drives the motor backward.
    pub fn reverse(&self, speed: f32) -> Result<(), RobotError> {
        self.set_speed(-speed.abs())
    }

    /// Stops the motor.
    pub fn stop(&self) -> Result<(), RobotError> {
        self.set_speed(0.0)
    }

    /// Sets the raw motor speed.
    pub fn set_speed(&self, speed: f32) -> Result<(), RobotError> {
        let clamped = speed.clamp(-1.0, 1.0);
        let mut driver = self
            .device
            .lock()
            .map_err(|_| RobotError::DeviceAccess("motor driver lock poisoned"))?;
        driver.set_speed(clamped);
        Ok(())
    }
}

/// A clonable handle to a sensor in the robot registry.
#[derive(Clone)]
pub struct SensorHandle {
    device: Arc<dyn SensorDevice>,
}

impl SensorHandle {
    fn new(device: Arc<dyn SensorDevice>) -> Self {
        Self { device }
    }

    /// Reads the current sensor value.
    pub fn read(&self) -> Result<SensorReading, RobotError> {
        Ok(self.device.read())
    }
}

/// Errors raised by the core robotics runtime.
#[derive(Debug)]
pub enum RobotError {
    Config(ConfigError),
    Backend(String),
    UnsupportedTarget {
        platform: PlatformKind,
        runtime: RuntimeMode,
    },
    MissingMotor(String),
    MissingSensor(String),
    DeviceAccess(&'static str),
}

impl Display for RobotError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Config(source) => write!(f, "{source}"),
            Self::Backend(source) => write!(f, "{source}"),
            Self::UnsupportedTarget { platform, runtime } => {
                write!(
                    f,
                    "target '{}' with runtime '{}' is not implemented yet",
                    platform, runtime
                )
            }
            Self::MissingMotor(name) => write!(f, "motor '{name}' is not registered"),
            Self::MissingSensor(name) => write!(f, "sensor '{name}' is not registered"),
            Self::DeviceAccess(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for RobotError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Config(source) => Some(source),
            Self::Backend(_) | Self::UnsupportedTarget { .. } => None,
            Self::MissingMotor(_) | Self::MissingSensor(_) | Self::DeviceAccess(_) => None,
        }
    }
}

fn build_devices(project: &ProjectConfig) -> Result<DeviceSet, RobotError> {
    match (project.target.platform, project.runtime.mode) {
        (_, RuntimeMode::Simulation) | (PlatformKind::Simulation, _) => {
            auton_sim::build_devices(project)
                .map_err(|error| RobotError::Backend(error.to_string()))
        }
        (PlatformKind::Esp32, RuntimeMode::Hardware) => auton_esp32::build_devices(&project.robot)
            .map_err(|error| RobotError::Backend(error.to_string())),
        (PlatformKind::RaspberryPi, _) | (PlatformKind::Arduino, _) => {
            Err(RobotError::UnsupportedTarget {
                platform: project.target.platform,
                runtime: project.runtime.mode,
            })
        }
    }
}

pub use auton_hal::{ImuReading, SensorReading};
