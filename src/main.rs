//! PowerSauce CLI - Linux power management utility
//!
//! A minimal CLI for querying system power state and requesting
//! power profile changes via power-profiles-daemon.

use powersauce::{PowerProfile, PowerSauce, PowerSauceError};
use std::env;
use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn print_help() {
    println!(
        r#"PowerSauce v{VERSION} - Linux Power Management CLI

USAGE:
    powersauce <COMMAND>

COMMANDS:
    status              Show current power state (profile, CPU, battery)
    set-profile <PROF>  Request a power profile change
    help                Show this help message
    version             Show version information

PROFILES:
    power-saver         Maximum battery life, reduced performance
    balanced            Balance between performance and power
    performance         Maximum performance, higher power usage

EXAMPLES:
    powersauce status
    powersauce set-profile power-saver
    powersauce set-profile performance
"#
    );
}

fn print_version() {
    println!("PowerSauce v{}", VERSION);
    println!("A Linux power management CLI for modern Ubuntu systems");
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        print_help();
        return ExitCode::from(0);
    }

    let result = match args[1].as_str() {
        "status" => cmd_status().await,
        "set-profile" => {
            if args.len() < 3 {
                eprintln!("Error: set-profile requires a profile name");
                eprintln!("Usage: powersauce set-profile <power-saver|balanced|performance>");
                return ExitCode::from(2);
            }
            cmd_set_profile(&args[2]).await
        }
        "help" | "--help" | "-h" => {
            print_help();
            Ok(())
        }
        "version" | "--version" | "-V" => {
            print_version();
            Ok(())
        }
        other => {
            eprintln!("Unknown command: {}", other);
            eprintln!("Run 'powersauce help' for usage information");
            return ExitCode::from(1);
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Error: {}", e);
            ExitCode::from(e.exit_code() as u8)
        }
    }
}

async fn cmd_status() -> Result<(), PowerSauceError> {
    let ps = PowerSauce::new().await?;
    let status = ps.status().await?;
    println!("{}", status);
    Ok(())
}

async fn cmd_set_profile(profile_name: &str) -> Result<(), PowerSauceError> {
    let profile: PowerProfile = profile_name.parse()?;
    let ps = PowerSauce::new().await?;
    
    println!("Requesting profile change to '{}'...", profile);
    ps.set_profile(profile).await?;
    
    // Verify the change
    match ps.try_get_profile().await? {
        Some(current) if current == profile => {
            println!("✓ Profile successfully changed to '{}'", current);
        }
        Some(current) => {
            println!("⚠ Profile change requested, current profile: '{}'", current);
        }
        None => {
            println!("ℹ Profile change requested via sysfs fallback (D-Bus unavailable)");
        }
    }
    
    Ok(())
}
