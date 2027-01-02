// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! CLI contract tests for `sigmaos-init-openrc` (help/version exit 0,
//! usage errors exit 2, operational failures exit 1, convert/enable
//! lifecycle plus the standalone render/validate contract).

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_sigmaos-init-openrc"))
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sigmaos-init-openrc-cli-{}-{}-{}",
        std::process::id(),
        tag,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

const UNIT: &str = "\
[Unit]
Description=SigmaOS agent supervisor

[Service]
ExecStart=/usr/bin/sigmaos-agent --foreground
Restart=always

[Install]
WantedBy=multi-user.target
";

#[test]
fn help_and_version_exit_zero_on_stdout_aaa() {
    // Arrange / Act / Assert
    for flag in ["--help", "-h"] {
        let out = bin().arg(flag).output().expect("run");
        assert!(out.status.success(), "{flag} failed");
        assert!(String::from_utf8_lossy(&out.stdout).contains("usage:"));
    }
    for flag in ["--version", "-V"] {
        let out = bin().arg(flag).output().expect("run");
        assert!(out.status.success(), "{flag} failed");
        assert!(String::from_utf8_lossy(&out.stdout).contains("sigmaos-init-openrc"));
    }
}

#[test]
fn usage_errors_exit_two_aaa() {
    // Arrange / Act / Assert
    let out = bin().arg("definitely-not-a-command").output().expect("run");
    assert_eq!(out.status.code(), Some(2));
    assert!(!out.stderr.is_empty());
    let out = bin().arg("convert").output().expect("run");
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn convert_writes_initd_script_and_runlevel_links_aaa() {
    // Arrange
    let dir = scratch("convert");
    let unit = dir.join("sigma-agent.service");
    fs::write(&unit, UNIT).expect("unit file");
    let out = dir.join("root");
    // Act
    let status = bin()
        .arg("convert")
        .arg("--unit")
        .arg(&unit)
        .arg("--out")
        .arg(&out)
        .arg("--json")
        .output()
        .expect("convert");
    // Assert
    assert!(
        status.status.success(),
        "{}",
        String::from_utf8_lossy(&status.stderr)
    );
    assert!(out.join("init.d/sigma-agent").is_file());
    assert!(out
        .join("runlevels/default/sigma-agent")
        .symlink_metadata()
        .is_ok());
    assert!(String::from_utf8_lossy(&status.stdout).contains("\"unit\":\"sigma-agent.service\""));

    let dry = dir.join("root-dry");
    let status = bin()
        .arg("convert")
        .arg("--unit")
        .arg(&unit)
        .arg("--out")
        .arg(&dry)
        .arg("--dry-run")
        .output()
        .expect("dry convert");
    assert!(status.status.success());
    assert!(!dry.join("init.d/sigma-agent").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn enable_disable_and_is_enabled_lifecycle_aaa() {
    // Arrange
    let dir = scratch("lifecycle");
    let state = dir.join("state");
    // Act
    let enabled = bin()
        .arg("is-enabled")
        .arg("--unit")
        .arg("sigma-agent.service")
        .arg("--target")
        .arg("multi-user.target")
        .arg("--state")
        .arg(&state)
        .arg("--json")
        .output()
        .expect("is-enabled before");
    // Assert
    assert_eq!(enabled.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&enabled.stdout).contains("\"enabled\":false"));

    let enable = bin()
        .arg("enable")
        .arg("--unit")
        .arg("sigma-agent.service")
        .arg("--target")
        .arg("multi-user.target")
        .arg("--state")
        .arg(&state)
        .output()
        .expect("enable");
    assert!(enable.status.success());

    let dry = bin()
        .arg("disable")
        .arg("--unit")
        .arg("sigma-agent.service")
        .arg("--target")
        .arg("multi-user.target")
        .arg("--state")
        .arg(&state)
        .arg("--dry-run")
        .output()
        .expect("dry disable");
    assert!(dry.status.success());
    assert!(state.join("default/sigma-agent").symlink_metadata().is_ok());

    let after = bin()
        .arg("is-enabled")
        .arg("--unit")
        .arg("sigma-agent.service")
        .arg("--target")
        .arg("multi-user.target")
        .arg("--state")
        .arg(&state)
        .output()
        .expect("is-enabled after");
    assert!(after.status.success());
    assert_eq!(String::from_utf8_lossy(&after.stdout).trim(), "true");

    let disable = bin()
        .arg("disable")
        .arg("--unit")
        .arg("sigma-agent.service")
        .arg("--target")
        .arg("multi-user.target")
        .arg("--state")
        .arg(&state)
        .output()
        .expect("disable");
    assert!(disable.status.success());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_renders_and_validates_openrc_script_aaa() {
    // Arrange
    let dir = scratch("render");
    let path = dir.join("sigma-demo-openrc.sh");
    // Act
    let rendered = bin()
        .args(["render-script", "sigma-demo", "/usr/bin/sigma-demo", "Demo"])
        .output()
        .expect("render");
    fs::write(&path, &rendered.stdout).unwrap();
    let val = bin()
        .args(["validate", path.to_str().unwrap()])
        .output()
        .expect("validate");
    let level = bin().arg("default-runlevel").output().expect("runlevel");
    let bad = bin()
        .args(["render-script", "bad/name", "/usr/bin/sigma-demo"])
        .output()
        .expect("bad");
    // Assert
    assert!(rendered.status.success());
    assert!(String::from_utf8_lossy(&rendered.stdout).starts_with("#!/sbin/openrc-run"));
    assert!(val.status.success());
    assert_eq!(String::from_utf8_lossy(&level.stdout).trim(), "default");
    assert!(!bad.status.success());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn convert_reports_missing_unit_as_operational_failure_aaa() {
    // Arrange
    let dir = scratch("missing");
    // Act
    let out = bin()
        .arg("convert")
        .arg("--unit")
        .arg(dir.join("nope.service"))
        .arg("--out")
        .arg(dir.join("out"))
        .output()
        .expect("missing unit");
    // Assert
    assert_eq!(out.status.code(), Some(1));
    assert!(!out.stderr.is_empty());
    let _ = fs::remove_dir_all(&dir);
}
