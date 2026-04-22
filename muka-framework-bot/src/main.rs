use auton_core::Robot;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let robot = Robot::from_project("muka.toml")?;

    robot.motor("left")?.forward(0.5)?;
    let imu = robot.sensor("imu")?.read()?;

    println!("{imu:?}");

    Ok(())
}
