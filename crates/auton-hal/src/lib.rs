//! Hardware abstraction traits and runtime-safe device wrappers.

/// A minimal motor control contract.
pub trait MotorDriver: Send {
    /// Sets the motor speed in the range `-1.0..=1.0`.
    fn set_speed(&mut self, speed: f32);
}

/// A minimal sensor contract.
pub trait Sensor: Send + Sync {
    /// The type produced when the sensor is read.
    type Output;

    /// Reads the latest value from the sensor.
    fn read(&self) -> Self::Output;
}

/// A reusable IMU reading payload for concrete devices.
#[derive(Debug, Clone)]
pub struct ImuReading {
    pub accel: [f32; 3],
    pub gyro: [f32; 3],
}

/// A runtime sensor payload used by the framework registry.
#[derive(Debug, Clone)]
pub enum SensorReading {
    Imu(ImuReading),
    Analog(f32),
    Digital(bool),
}

/// Object-safe motor device wrapper for the runtime registry.
pub trait MotorDevice: Send {
    fn set_speed(&mut self, speed: f32);
}

impl<T> MotorDevice for T
where
    T: MotorDriver,
{
    fn set_speed(&mut self, speed: f32) {
        MotorDriver::set_speed(self, speed);
    }
}

/// Object-safe sensor device wrapper for the runtime registry.
pub trait SensorDevice: Send + Sync {
    fn read(&self) -> SensorReading;
}

impl<T> SensorDevice for T
where
    T: Sensor<Output = SensorReading>,
{
    fn read(&self) -> SensorReading {
        Sensor::read(self)
    }
}

/// A board/runtime-specific collection of instantiated devices.
#[derive(Default)]
pub struct DeviceSet {
    motors: Vec<(String, Box<dyn MotorDevice>)>,
    sensors: Vec<(String, Box<dyn SensorDevice>)>,
}

impl DeviceSet {
    /// Creates an empty device set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a motor to the set.
    pub fn add_motor(&mut self, name: impl Into<String>, device: Box<dyn MotorDevice>) {
        self.motors.push((name.into(), device));
    }

    /// Adds a sensor to the set.
    pub fn add_sensor(&mut self, name: impl Into<String>, device: Box<dyn SensorDevice>) {
        self.sensors.push((name.into(), device));
    }

    /// Consumes the set and returns the raw registry parts.
    pub fn into_parts(
        self,
    ) -> (
        Vec<(String, Box<dyn MotorDevice>)>,
        Vec<(String, Box<dyn SensorDevice>)>,
    ) {
        (self.motors, self.sensors)
    }
}
