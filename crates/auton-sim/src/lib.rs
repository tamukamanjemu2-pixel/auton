//! Lightweight simulation backend for projects without hardware.

use std::fmt::{Display, Formatter};

use auton_config::{MotorConfig, ProjectConfig, SensorConfig};
use auton_hal::{
    DeviceSet, ImuReading, MotorDevice, MotorDriver, Sensor, SensorDevice, SensorReading,
};

/// Errors raised while constructing simulated devices.
#[derive(Debug)]
pub enum SimulationError {
    UnsupportedMotorType { name: String, kind: String },
    UnsupportedSensorType { name: String, kind: String },
}

impl Display for SimulationError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedMotorType { name, kind } => {
                write!(
                    f,
                    "unsupported simulated motor type '{kind}' for motor '{name}'"
                )
            }
            Self::UnsupportedSensorType { name, kind } => {
                write!(
                    f,
                    "unsupported simulated sensor type '{kind}' for sensor '{name}'"
                )
            }
        }
    }
}

impl std::error::Error for SimulationError {}

/// Builds a simulated device set from the project definition.
pub fn build_devices(project: &ProjectConfig) -> Result<DeviceSet, SimulationError> {
    let mut devices = DeviceSet::new();

    for (name, motor) in &project.robot.motors {
        devices.add_motor(
            name.clone(),
            build_motor(name, motor, &project.project.name, &project.target.board)?,
        );
    }

    for (name, sensor) in &project.robot.sensors {
        devices.add_sensor(
            name.clone(),
            build_sensor(name, sensor, project.simulation.noise_level)?,
        );
    }

    Ok(devices)
}

struct SimMotor {
    project: String,
    board: String,
    name: String,
}

impl SimMotor {
    fn new(project: impl Into<String>, board: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            project: project.into(),
            board: board.into(),
            name: name.into(),
        }
    }
}

impl MotorDriver for SimMotor {
    fn set_speed(&mut self, speed: f32) {
        println!(
            "[sim] project '{}' board '{}' motor '{}' -> {:.2}",
            self.project, self.board, self.name, speed
        );
    }
}

struct SimImu {
    name: String,
    noise_level: f32,
}

impl SimImu {
    fn new(name: impl Into<String>, noise_level: f32) -> Self {
        Self {
            name: name.into(),
            noise_level,
        }
    }
}

impl Sensor for SimImu {
    type Output = SensorReading;

    fn read(&self) -> Self::Output {
        println!(
            "[sim] sensor '{}' sampled with synthetic noise {:.3}",
            self.name, self.noise_level
        );

        SensorReading::Imu(ImuReading {
            accel: [0.01 + self.noise_level, 0.02 - self.noise_level, 0.98],
            gyro: [0.10, self.noise_level, -0.05],
        })
    }
}

fn build_motor(
    name: &str,
    config: &MotorConfig,
    project_name: &str,
    board: &str,
) -> Result<Box<dyn MotorDevice>, SimulationError> {
    match config.driver_type.as_str() {
        "pwm" => Ok(Box::new(SimMotor::new(project_name, board, name))),
        other => Err(SimulationError::UnsupportedMotorType {
            name: name.to_string(),
            kind: other.to_string(),
        }),
    }
}

fn build_sensor(
    name: &str,
    config: &SensorConfig,
    noise_level: f32,
) -> Result<Box<dyn SensorDevice>, SimulationError> {
    match config.sensor_type.as_str() {
        "mpu6050" => Ok(Box::new(SimImu::new(name, noise_level))),
        other => Err(SimulationError::UnsupportedSensorType {
            name: name.to_string(),
            kind: other.to_string(),
        }),
    }
}
