// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use std::process::Command;

#[test]
fn cli_renders_and_validates_openrc_script() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_sigmaos-init-openrc");
    let path = std::env::temp_dir().join(format!(
        "sigmaos-init-openrc-it-{}-{}.sh",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));

    // Act
    let rendered = Command::new(bin)
        .args(["render-script", "sigma-demo", "/usr/bin/sigma-demo", "Demo"])
        .output()
        .expect("render");
    assert!(rendered.status.success());
    std::fs::write(&path, &rendered.stdout).unwrap();
    let val = Command::new(bin)
        .args(["validate", path.to_str().unwrap()])
        .output()
        .expect("validate");
    let bad = Command::new(bin)
        .args(["render-script", "bad/name", "/usr/bin/sigma-demo"])
        .output()
        .expect("bad");

    // Assert
    assert!(String::from_utf8_lossy(&rendered.stdout).starts_with("#!/sbin/openrc-run"));
    assert!(val.status.success());
    assert!(!bad.status.success());
    let _ = std::fs::remove_file(&path);
}
