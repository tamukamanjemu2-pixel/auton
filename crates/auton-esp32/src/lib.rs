//! Mock ESP32 device implementations used by the MVP.

use std::fmt::{Display, Formatter};

use auton_config::{MotorConfig, RobotConfig, SensorConfig};
use auton_hal::{
    DeviceSet, ImuReading, MotorDevice, MotorDriver, Sensor, SensorDevice, SensorReading,
};

/// Mock PWM motor driver for ESP32.
pub struct Esp32Motor {
    name: String,
    pin: u8,
}

impl Esp32Motor {
    pub fn new(name: impl Into<String>, pin: u8) -> Self {
        Self {
            name: name.into(),
            pin,
        }
    }
}

impl MotorDriver for Esp32Motor {
    fn set_speed(&mut self, speed: f32) {
        println!(
            "[esp32] motor '{}' on pin {} set to {:.2}",
            self.name, self.pin, speed
        );
    }
}

/// Mock MPU6050-style IMU for ESP32.
pub struct Esp32Imu {
    name: String,
    bus: String,
}

impl Esp32Imu {
    pub fn new(name: impl Into<String>, bus: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            bus: bus.into(),
        }
    }
}

impl Sensor for Esp32Imu {
    type Output = SensorReading;

    fn read(&self) -> Self::Output {
        println!("[esp32] sensor '{}' read from {}", self.name, self.bus);

        SensorReading::Imu(ImuReading {
            accel: [0.01, 0.02, 0.98],
            gyro: [0.10, 0.00, -0.05],
        })
    }
}

/// Errors raised while constructing ESP32 device mocks.
#[derive(Debug)]
pub enum Esp32Error {
    UnsupportedMotorType { name: String, kind: String },
    UnsupportedSensorType { name: String, kind: String },
}

impl Display for Esp32Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedMotorType { name, kind } => {
                write!(f, "unsupported motor type '{kind}' for motor '{name}'")
            }
            Self::UnsupportedSensorType { name, kind } => {
                write!(f, "unsupported sensor type '{kind}' for sensor '{name}'")
            }
        }
    }
}

impl std::error::Error for Esp32Error {}

/// Builds mock ESP32 devices from a parsed robot configuration.
pub fn build_devices(config: &RobotConfig) -> Result<DeviceSet, Esp32Error> {
    let mut devices = DeviceSet::new();

    for (name, motor) in &config.motors {
        devices.add_motor(name.clone(), build_motor(name, motor)?);
    }

    for (name, sensor) in &config.sensors {
        devices.add_sensor(name.clone(), build_sensor(name, sensor)?);
    }

    Ok(devices)
}

fn build_motor(name: &str, config: &MotorConfig) -> Result<Box<dyn MotorDevice>, Esp32Error> {
    match config.driver_type.as_str() {
        "pwm" => Ok(Box::new(Esp32Motor::new(name, config.pin))),
        other => Err(Esp32Error::UnsupportedMotorType {
            name: name.to_string(),
            kind: other.to_string(),
        }),
    }
}

fn build_sensor(name: &str, config: &SensorConfig) -> Result<Box<dyn SensorDevice>, Esp32Error> {
    match config.sensor_type.as_str() {
        "mpu6050" => Ok(Box::new(Esp32Imu::new(name, config.bus.clone()))),
        other => Err(Esp32Error::UnsupportedSensorType {
            name: name.to_string(),
            kind: other.to_string(),
        }),
    }
}
