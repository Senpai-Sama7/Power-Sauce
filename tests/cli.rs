#[cfg(target_os = "linux")]
#[test]
fn cli_status_runs() {
    use std::path::Path;
    use std::process::Command;

    if !Path::new("/sys/devices/system/cpu").exists() {
        eprintln!("skipping: /sys/devices/system/cpu not available");
        return;
    }

    let output = Command::new(env!("CARGO_BIN_EXE_powersauce"))
        .arg("status")
        .output()
        .expect("failed to run powersauce");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("PowerSauce System Status"));
}

#[cfg(target_os = "linux")]
#[test]
fn cli_set_profile_sysfs_fallback() {
    use std::fs;
    use std::process::Command;
    use tempfile::tempdir;

    let dir = tempdir().expect("tempdir");
    let sys_cpu = dir.path().join("sys/devices/system/cpu");
    let policy = sys_cpu.join("cpu0/cpufreq");
    fs::create_dir_all(&policy).unwrap();

    fs::write(
        policy.join("scaling_available_governors"),
        "powersave performance\n",
    )
    .unwrap();
    fs::write(policy.join("scaling_governor"), "powersave\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_powersauce"))
        .env("POWERSAUCE_DISABLE_DBUS", "1")
        .env(
            "POWERSAUCE_SYSFS_BASE",
            sys_cpu.to_string_lossy().to_string(),
        )
        .arg("set-profile")
        .arg("performance")
        .output()
        .expect("failed to run powersauce");

    assert!(output.status.success());

    let governor = fs::read_to_string(policy.join("scaling_governor")).unwrap();
    assert_eq!(governor.trim(), "performance");
}
