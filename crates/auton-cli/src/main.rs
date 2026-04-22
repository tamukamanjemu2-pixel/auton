use std::fmt::{Display, Formatter};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use auton_config::{PlatformKind, ProjectConfig, RuntimeMode};
use auton_core::Robot;
use clap::{Parser, Subcommand, ValueEnum};

const DEFAULT_MAIN_RS: &str = r#"use auton_core::Robot;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let robot = Robot::from_project("muka.toml")?;

    robot.motor("left")?.forward(0.5)?;
    let imu = robot.sensor("imu")?.read()?;

    println!("{imu:?}");

    Ok(())
}
"#;

const DEFAULT_PROJECT_CARGO_TOML: &str = r#"[package]
name = "__PROJECT_NAME__"
version = "0.1.0"
edition = "2021"

[dependencies]
auton-core = { path = "../crates/auton-core" }

[workspace]
"#;

#[derive(Parser)]
#[command(name = "muka", about = "CLI tooling for the auton hardware framework")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Create a new auton project.
    New {
        project_name: String,
        /// Primary board family for the project.
        #[arg(long, value_enum, default_value_t = PlatformArg::Esp32)]
        platform: PlatformArg,
        /// Default runtime used by `muka run`.
        #[arg(long, value_enum, default_value_t = RuntimeArg::Simulation)]
        runtime: RuntimeArg,
    },
    /// Run the project using the runtime declared in `muka.toml`.
    Run {
        /// Path to the project configuration file.
        #[arg(long, default_value = "muka.toml")]
        config: PathBuf,
    },
    /// Force the project to run in simulation mode.
    Sim {
        /// Path to the project configuration file.
        #[arg(long, default_value = "muka.toml")]
        config: PathBuf,
    },
    /// Print deployment intent for the configured target.
    Deploy {
        /// Path to the project configuration file.
        #[arg(long, default_value = "muka.toml")]
        config: PathBuf,
    },
    /// Inspect local toolchain availability and supported targets.
    Doctor,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum PlatformArg {
    Esp32,
    RaspberryPi,
    Arduino,
    Simulation,
}

impl PlatformArg {
    fn as_config_value(self) -> &'static str {
        match self {
            Self::Esp32 => "esp32",
            Self::RaspberryPi => "raspberry-pi",
            Self::Arduino => "arduino",
            Self::Simulation => "simulation",
        }
    }

    fn default_board(self) -> &'static str {
        match self {
            Self::Esp32 => "esp32-devkit-v1",
            Self::RaspberryPi => "raspberry-pi-5",
            Self::Arduino => "arduino-uno",
            Self::Simulation => "virtual-generic",
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum RuntimeArg {
    Hardware,
    Simulation,
}

impl RuntimeArg {
    fn as_config_value(self) -> &'static str {
        match self {
            Self::Hardware => "hardware",
            Self::Simulation => "simulation",
        }
    }
}

fn main() {
    if let Err(error) = run_cli() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run_cli() -> Result<(), CliError> {
    let cli = Cli::parse();

    match cli.command {
        Commands::New {
            project_name,
            platform,
            runtime,
        } => create_project(&project_name, platform, runtime),
        Commands::Run { config } => run_project(&config, None),
        Commands::Sim { config } => run_project(&config, Some(RuntimeMode::Simulation)),
        Commands::Deploy { config } => deploy_project(&config),
        Commands::Doctor => doctor(),
    }
}

fn create_project(
    project_name: &str,
    platform: PlatformArg,
    runtime: RuntimeArg,
) -> Result<(), CliError> {
    let root = PathBuf::from(project_name);
    let src_dir = root.join("src");

    fs::create_dir_all(&src_dir).map_err(|source| CliError::Io {
        context: format!("failed to create project directory '{}'", root.display()),
        source,
    })?;

    write_file(
        root.join("muka.toml"),
        &render_project_manifest(project_name, platform, runtime),
    )?;
    write_file(
        root.join("Cargo.toml"),
        &DEFAULT_PROJECT_CARGO_TOML.replace("__PROJECT_NAME__", project_name),
    )?;
    write_file(src_dir.join("main.rs"), DEFAULT_MAIN_RS)?;

    println!("created auton project at {}", root.display());
    Ok(())
}

fn render_project_manifest(
    project_name: &str,
    platform: PlatformArg,
    runtime: RuntimeArg,
) -> String {
    format!(
        r#"[project]
name = "{project_name}"

[target]
platform = "{platform}"
board = "{board}"

[runtime]
mode = "{runtime}"

[simulation]
step_delay_ms = 120
noise_level = 0.02

[robot.motors.left]
type = "pwm"
pin = 12

[robot.sensors.imu]
type = "mpu6050"
bus = "i2c1"
"#,
        platform = platform.as_config_value(),
        board = platform.default_board(),
        runtime = runtime.as_config_value(),
    )
}

fn run_project(config_path: &Path, forced_mode: Option<RuntimeMode>) -> Result<(), CliError> {
    let project = ProjectConfig::from_file(config_path).map_err(CliError::Config)?;
    let active_project = match forced_mode {
        Some(mode) => project.with_runtime_mode(mode),
        None => project,
    };
    let robot = Robot::from_project_config(&active_project).map_err(CliError::Robot)?;
    let motor = robot.motor("left").map_err(CliError::Robot)?;
    let sensor = robot.sensor("imu").map_err(CliError::Robot)?;

    println!(
        "running project '{}' on {} using {} mode",
        robot.project_name(),
        robot.platform(),
        robot.runtime()
    );

    for step in [0.25_f32, 0.50, 0.75] {
        motor.forward(step).map_err(CliError::Robot)?;
        let reading = sensor.read().map_err(CliError::Robot)?;
        println!("demo step speed={step:.2} reading={reading:?}");
        thread::sleep(Duration::from_millis(
            active_project.simulation.step_delay_ms,
        ));
    }

    motor.stop().map_err(CliError::Robot)?;
    Ok(())
}

fn deploy_project(config_path: &Path) -> Result<(), CliError> {
    let project = ProjectConfig::from_file(config_path).map_err(CliError::Config)?;

    match (project.target.platform, project.runtime.mode) {
        (_, RuntimeMode::Simulation) | (PlatformKind::Simulation, _) => {
            println!(
                "project '{}' is configured for simulation; no deployment is required",
                project.project.name
            );
        }
        (PlatformKind::Esp32, RuntimeMode::Hardware) => {
            println!(
                "deploy target: project='{}' platform='{}' board='{}'",
                project.project.name, project.target.platform, project.target.board
            );
            println!("TODO: integrate flashing and serial monitor orchestration for ESP32");
        }
        (PlatformKind::RaspberryPi, _) | (PlatformKind::Arduino, _) => {
            println!(
                "deploy target '{}' is recognized, but deployment tooling is not implemented yet",
                project.target.platform
            );
        }
    }

    Ok(())
}

fn doctor() -> Result<(), CliError> {
    println!("auton doctor");
    println!("supported platforms: esp32, raspberry-pi, arduino, simulation");
    println!("implemented runtimes: esp32 hardware mock, cross-platform simulation");
    println!(
        "cargo: {}",
        version_line("cargo").unwrap_or_else(|| "not found".to_string())
    );
    println!(
        "rustc: {}",
        version_line("rustc").unwrap_or_else(|| "not found".to_string())
    );
    Ok(())
}

fn version_line(binary: &str) -> Option<String> {
    let output = Command::new(binary).arg("--version").output().ok()?;
    if !output.status.success() {
        return None;
    }

    String::from_utf8(output.stdout)
        .ok()
        .map(|line| line.trim().to_string())
}

fn write_file(path: PathBuf, contents: &str) -> Result<(), CliError> {
    if path.exists() {
        return Err(CliError::AlreadyExists(path));
    }

    fs::write(&path, contents).map_err(|source| CliError::Io {
        context: format!("failed to write '{}'", path.display()),
        source,
    })
}

#[derive(Debug)]
enum CliError {
    AlreadyExists(PathBuf),
    Config(auton_config::ConfigError),
    Io {
        context: String,
        source: std::io::Error,
    },
    Robot(auton_core::RobotError),
}

impl Display for CliError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AlreadyExists(path) => write!(
                f,
                "refusing to overwrite existing file '{}'",
                path.display()
            ),
            Self::Config(source) => write!(f, "{source}"),
            Self::Io { context, source } => write!(f, "{context}: {source}"),
            Self::Robot(source) => write!(f, "{source}"),
        }
    }
}

impl std::error::Error for CliError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::AlreadyExists(_) => None,
            Self::Config(source) => Some(source),
            Self::Io { source, .. } => Some(source),
            Self::Robot(source) => Some(source),
        }
    }
}
