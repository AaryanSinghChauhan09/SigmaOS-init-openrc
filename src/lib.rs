// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! sigmaos-init-openrc — systemd-unit to OpenRC service-script translation
//! and runlevel enable-state management for SigmaOS.
//!
//! The crate deliberately has zero third-party dependencies so overlay
//! builds stay offline-reproducible. Everything the CLI does is available
//! as pure library calls with typed errors, which keeps maintainer-script
//! consumers (`enable`, `disable`, `is-enabled`) testable without a live
//! init system.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// Errors surfaced by unit parsing, OpenRC translation, or enable-state updates.
#[derive(Debug, PartialEq, Eq)]
pub enum InitOpenrcError {
    /// Malformed unit text (missing `=`, stray section header, and so on).
    Parse(String),
    /// Well-formed text that violates translation invariants.
    Semantic(String),
    /// Filesystem access failed.
    Io(String),
}

impl fmt::Display for InitOpenrcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(m) => write!(f, "unit parse error: {m}"),
            Self::Semantic(m) => write!(f, "unit semantic error: {m}"),
            Self::Io(m) => write!(f, "i/o error: {m}"),
        }
    }
}

impl std::error::Error for InitOpenrcError {}

/// Parsed subset of a systemd-style unit file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemdUnit {
    /// Unit identifier (`sigma-agent.service`).
    pub name: String,
    /// `[Unit] Description=`.
    pub description: Option<String>,
    /// `[Service] ExecStart=` split into argv with quoting honoured.
    pub exec_start: Option<Vec<String>>,
    /// `[Service] Restart=` policy.
    pub restart: Option<String>,
    /// `[Service] User=` drop-credential account.
    pub user: Option<String>,
    /// `[Service] WorkingDirectory=`.
    pub working_directory: Option<String>,
    /// `[Install] WantedBy=` targets.
    pub wanted_by: Vec<String>,
    /// `[Service] Environment=` assignments.
    pub environment: Vec<String>,
    /// `[Unit] After=` ordering references.
    pub after: Vec<String>,
}

const RESTART_POLICIES: [&str; 5] = ["no", "on-success", "on-failure", "on-abort", "always"];

/// Split a `key=value` pair on the first `=`, trimming surrounding space.
fn split_assignment(line: &str) -> Result<(String, String), InitOpenrcError> {
    let (key, value) = line
        .split_once('=')
        .ok_or_else(|| InitOpenrcError::Parse(format!("assignment without '=': {line}")))?;
    Ok((key.trim().to_string(), value.trim().to_string()))
}

/// Shell-compatible argv splitter honouring single/double quotes and
/// backslash escapes; used for `ExecStart=` translation.
pub fn split_argv(input: &str) -> Result<Vec<String>, InitOpenrcError> {
    let mut words: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut chars = input.chars().peekable();
    let mut started_word = false;
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                started_word = true;
                for inner in chars.by_ref() {
                    if inner == '\'' {
                        break;
                    }
                    current.push(inner);
                }
            }
            '"' => {
                started_word = true;
                let mut escaped = false;
                for inner in chars.by_ref() {
                    if escaped {
                        current.push(inner);
                        escaped = false;
                        continue;
                    }
                    match inner {
                        '\\' => escaped = true,
                        '"' => break,
                        other => current.push(other),
                    }
                }
            }
            '\\' => {
                started_word = true;
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            c if c.is_whitespace() => {
                if started_word {
                    words.push(std::mem::take(&mut current));
                    started_word = false;
                }
            }
            other => {
                started_word = true;
                current.push(other);
            }
        }
    }
    if started_word {
        words.push(current);
    }
    if words.is_empty() {
        return Err(InitOpenrcError::Semantic("empty argv".to_string()));
    }
    Ok(words)
}

/// Parse a systemd-style unit file body into a [`SystemdUnit`].
pub fn parse_unit(name: &str, text: &str) -> Result<SystemdUnit, InitOpenrcError> {
    let mut unit = SystemdUnit {
        name: name.to_string(),
        description: None,
        exec_start: None,
        restart: None,
        user: None,
        working_directory: None,
        wanted_by: Vec::new(),
        environment: Vec::new(),
        after: Vec::new(),
    };
    let mut section = String::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_string();
            if section.is_empty() {
                return Err(InitOpenrcError::Parse(format!(
                    "line {}: empty section header",
                    index + 1
                )));
            }
            continue;
        }
        let (key, value) = split_assignment(line)?;
        match (section.as_str(), key.as_str()) {
            ("Unit", "Description") => unit.description = Some(value),
            ("Unit", "After") => unit.after.extend(split_list(&value)),
            ("Service", "ExecStart") => {
                let argv = split_argv(&value)?;
                unit.exec_start = Some(argv);
            }
            ("Service", "Restart") => {
                if !RESTART_POLICIES.contains(&value.as_str()) {
                    return Err(InitOpenrcError::Semantic(format!(
                        "unsupported Restart= policy '{value}'"
                    )));
                }
                unit.restart = Some(value);
            }
            ("Service", "User") => unit.user = Some(value),
            ("Service", "WorkingDirectory") => unit.working_directory = Some(value),
            ("Service", "Environment") => unit.environment.push(value),
            ("Install", "WantedBy") => unit.wanted_by.extend(split_list(&value)),
            _ => {
                return Err(InitOpenrcError::Parse(format!(
                    "line {}: '{key}' outside a recognised section",
                    index + 1
                )));
            }
        }
    }
    Ok(unit)
}

fn split_list(value: &str) -> Vec<String> {
    value
        .split_whitespace()
        .map(str::to_string)
        .collect::<Vec<String>>()
}

/// OpenRC service name derived from a unit name (`sigma-agent.service`
/// becomes `sigma-agent`); rejects traversal-shaped identifiers.
pub fn service_name(unit: &str) -> Result<String, InitOpenrcError> {
    let stem = unit.strip_suffix(".service").unwrap_or(unit);
    if stem.is_empty()
        || stem.starts_with('.')
        || stem
            .chars()
            .any(|c| !(c.is_ascii_alphanumeric() || "_.@:-".contains(c)))
    {
        return Err(InitOpenrcError::Semantic(format!(
            "unsafe OpenRC service name '{unit}'"
        )));
    }
    Ok(stem.to_string())
}

/// Map a systemd install target onto the OpenRC runlevel that owns it.
///
/// Well-known boot targets collapse onto the two standard runlevels; any
/// other validated target keeps a stem-derived runlevel so custom targets
/// still enable deterministically.
pub fn target_runlevel(target: &str) -> Result<String, InitOpenrcError> {
    let stem = target
        .strip_suffix(".target")
        .or_else(|| target.strip_suffix(".service"))
        .unwrap_or(target);
    let mapped = match stem {
        "multi-user" | "graphical" | "default" => "default",
        "network" | "network-online" | "boot" | "sysinit" => "boot",
        other => other,
    };
    if mapped.is_empty()
        || mapped
            .chars()
            .any(|c| !(c.is_ascii_alphanumeric() || "_.@:-".contains(c)))
    {
        return Err(InitOpenrcError::Semantic(format!(
            "unsafe runlevel '{target}'"
        )));
    }
    Ok(mapped.to_string())
}

fn sh_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// Translate an `After=` ordering reference into an OpenRC dependency name.
fn dependency_name(reference: &str) -> Option<String> {
    match reference.trim() {
        "network.target" | "network-online.target" => Some("net".to_string()),
        other => {
            let stem = other
                .strip_suffix(".service")
                .or_else(|| other.strip_suffix(".target"))
                .unwrap_or(other);
            if stem.is_empty()
                || stem
                    .chars()
                    .any(|c| !(c.is_ascii_alphanumeric() || "_.@:-".contains(c)))
            {
                None
            } else {
                Some(stem.to_string())
            }
        }
    }
}

/// Generated OpenRC payload: ordered `(relative path, content)` pairs — the
/// `/etc/init.d/` script plus the runlevel memberships that enable it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenrcFiles {
    /// Unit the files were generated from.
    pub unit: String,
    /// Deterministically ordered file entries.
    pub files: Vec<(String, String)>,
}

impl OpenrcFiles {
    /// Compact JSON rendering (stable ordering, no external crates).
    pub fn to_json(&self) -> String {
        let entries: Vec<String> = self
            .files
            .iter()
            .map(|(path, content)| {
                format!(
                    "{{\"path\":\"{}\",\"bytes\":{}}}",
                    json_escape(path),
                    content.len()
                )
            })
            .collect();
        format!(
            "{{\"unit\":\"{}\",\"files\":[{}]}}",
            json_escape(&self.unit),
            entries.join(",")
        )
    }
}

fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Translate a parsed unit into the OpenRC script plus runlevel memberships.
///
/// Emits an `openrc-run` script with the foreground command, credential and
/// directory policy, supervision or background/pidfile policy derived from
/// `Restart=`, and a `depend()` block translated from `After=` ordering.
/// Enable-state handling lives in [`set_enabled`] so translation itself
/// stays side-effect free.
pub fn unit_to_openrc(unit: &SystemdUnit) -> Result<OpenrcFiles, InitOpenrcError> {
    let stem = service_name(&unit.name)?;
    let argv = unit.exec_start.clone().ok_or_else(|| {
        InitOpenrcError::Semantic(format!("unit '{}' has no ExecStart=", unit.name))
    })?;
    let program = argv.first().cloned().ok_or_else(|| {
        InitOpenrcError::Semantic(format!("unit '{}' has an empty ExecStart=", unit.name))
    })?;
    if !program.starts_with('/') {
        return Err(InitOpenrcError::Semantic(format!(
            "ExecStart program must be absolute: '{program}'"
        )));
    }
    for arg in &argv {
        if arg.contains('\n') {
            return Err(InitOpenrcError::Semantic(
                "ExecStart argument contains a newline".to_string(),
            ));
        }
    }

    let mut script = String::from("#!/sbin/openrc-run\n\n");
    if let Some(desc) = &unit.description {
        script.push_str(&format!("description=\"{desc}\"\n"));
    }
    script.push_str(&format!("command=\"{program}\"\n"));
    if argv.len() > 1 {
        let quoted: Vec<String> = argv[1..].iter().map(|a| sh_quote(a)).collect();
        script.push_str(&format!("command_args=\"{}\"\n", quoted.join(" ")));
    }
    if let Some(user) = &unit.user {
        script.push_str(&format!("command_user={}\n", sh_quote(user)));
    }
    if let Some(dir) = &unit.working_directory {
        script.push_str(&format!("directory={}\n", sh_quote(dir)));
    }
    let supervised = unit
        .restart
        .as_deref()
        .map(|policy| policy != "no")
        .unwrap_or(false);
    if supervised {
        script.push_str("supervisor=supervise-daemon\n");
    } else {
        script.push_str("command_background=true\n");
        script.push_str(&format!("pidfile=\"/run/{stem}.pid\"\n"));
    }
    for assignment in &unit.environment {
        let (key, value) = assignment
            .split_once('=')
            .ok_or_else(|| InitOpenrcError::Semantic(format!("bad Environment= '{assignment}'")))?;
        if key.is_empty() || key.contains(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
            return Err(InitOpenrcError::Semantic(format!(
                "bad Environment key in '{assignment}'"
            )));
        }
        script.push_str(&format!("export {key}={}\n", sh_quote(value)));
    }
    script.push_str("\ndepend() {\n");
    let mut deps: Vec<String> = unit
        .after
        .iter()
        .filter_map(|reference| dependency_name(reference))
        .collect();
    deps.sort();
    deps.dedup();
    if deps.is_empty() {
        deps.push("net".to_string());
    }
    script.push_str(&format!("\tneed {}\n", deps.join(" ")));
    script.push_str("}\n");

    let mut files: Vec<(String, String)> = Vec::new();
    files.push((format!("init.d/{stem}"), script));
    for target in &unit.wanted_by {
        let runlevel = target_runlevel(target)?;
        files.push((
            format!("runlevels/{runlevel}/{stem}"),
            format!("/etc/init.d/{stem}\n"),
        ));
    }
    Ok(OpenrcFiles {
        unit: unit.name.clone(),
        files,
    })
}

/// Write an [`OpenrcFiles`] payload under `root`, honouring `dry_run`.
///
/// `init.d/` entries become executable scripts; `runlevels/` entries become
/// symlinks pointing at the generated service script.
pub fn write_openrc_files(
    root: &Path,
    files: &OpenrcFiles,
    dry_run: bool,
) -> Result<(), InitOpenrcError> {
    for (relative, content) in &files.files {
        let path = safe_join(root, relative)?;
        if dry_run {
            continue;
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| InitOpenrcError::Io(format!("mkdir {}: {e}", parent.display())))?;
        }
        if relative.starts_with("runlevels/") {
            let target = content.trim_end();
            let tmp = path.with_extension("tmp");
            let _ = fs::remove_file(&tmp);
            std::os::unix::fs::symlink(target, &tmp)
                .map_err(|e| InitOpenrcError::Io(format!("symlink {}: {e}", tmp.display())))?;
            if path.symlink_metadata().is_ok() {
                fs::remove_file(&path)
                    .map_err(|e| InitOpenrcError::Io(format!("unlink {}: {e}", path.display())))?;
            }
            fs::rename(&tmp, &path)
                .map_err(|e| InitOpenrcError::Io(format!("rename {}: {e}", path.display())))?;
        } else {
            let tmp = path.with_extension("tmp");
            fs::write(&tmp, content)
                .map_err(|e| InitOpenrcError::Io(format!("write {}: {e}", tmp.display())))?;
            fs::rename(&tmp, &path)
                .map_err(|e| InitOpenrcError::Io(format!("rename {}: {e}", path.display())))?;
            set_executable(&path)?;
        }
    }
    Ok(())
}

fn safe_join(root: &Path, relative: &str) -> Result<PathBuf, InitOpenrcError> {
    let mut path = PathBuf::from(root);
    for component in Path::new(relative).components() {
        let as_str = component.as_os_str().to_string_lossy().to_string();
        if as_str == ".." {
            return Err(InitOpenrcError::Semantic(format!(
                "refusing traversal path '{relative}'"
            )));
        }
        path.push(as_str);
    }
    Ok(path)
}

fn set_executable(path: &Path) -> Result<(), InitOpenrcError> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(path)
        .map_err(|e| InitOpenrcError::Io(format!("stat {}: {e}", path.display())))?
        .permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms)
        .map_err(|e| InitOpenrcError::Io(format!("chmod {}: {e}", path.display())))
}

/// Path of the runlevel membership symlink for a unit inside a state root.
fn membership_path(root: &Path, runlevel: &str, stem: &str) -> PathBuf {
    root.join(runlevel).join(stem)
}

/// Read enable-state as `(service, runlevel)` pairs derived from the
/// runlevel membership symlinks that actually exist under `root`.
pub fn read_enabled(root: &Path) -> Result<Vec<(String, String)>, InitOpenrcError> {
    if !root.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let runlevels = fs::read_dir(root)
        .map_err(|e| InitOpenrcError::Io(format!("read {}: {e}", root.display())))?;
    for runlevel in runlevels {
        let runlevel =
            runlevel.map_err(|e| InitOpenrcError::Io(format!("scan {}: {e}", root.display())))?;
        let level_name = runlevel.file_name().to_string_lossy().to_string();
        if !runlevel.path().is_dir() || level_name.starts_with('.') {
            continue;
        }
        let members = fs::read_dir(runlevel.path())
            .map_err(|e| InitOpenrcError::Io(format!("scan {}: {e}", runlevel.path().display())))?;
        for member in members {
            let member = member.map_err(|e| {
                InitOpenrcError::Io(format!("scan {}: {e}", runlevel.path().display()))
            })?;
            out.push((
                member.file_name().to_string_lossy().to_string(),
                level_name.clone(),
            ));
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

/// Set or clear a runlevel membership symlink; returns whether state changed.
///
/// Writes are atomic (temp symlink plus rename) and skipped under `dry_run`.
pub fn set_enabled(
    root: &Path,
    unit: &str,
    target: &str,
    enabled: bool,
    dry_run: bool,
) -> Result<bool, InitOpenrcError> {
    let stem = service_name(unit)?;
    let runlevel = target_runlevel(target)?;
    let link = membership_path(root, &runlevel, &stem);
    let exists = link.symlink_metadata().is_ok();
    if exists == enabled {
        return Ok(false);
    }
    if dry_run {
        return Ok(true);
    }
    if enabled {
        fs::create_dir_all(root.join(&runlevel)).map_err(|e| {
            InitOpenrcError::Io(format!("mkdir {}: {e}", root.join(&runlevel).display()))
        })?;
        let tmp = root.join(&runlevel).join(format!(".{stem}.tmp"));
        let _ = fs::remove_file(&tmp);
        std::os::unix::fs::symlink(format!("/etc/init.d/{stem}"), &tmp)
            .map_err(|e| InitOpenrcError::Io(format!("symlink {}: {e}", tmp.display())))?;
        fs::rename(&tmp, &link)
            .map_err(|e| InitOpenrcError::Io(format!("rename {}: {e}", link.display())))?;
    } else {
        fs::remove_file(&link)
            .map_err(|e| InitOpenrcError::Io(format!("unlink {}: {e}", link.display())))?;
    }
    Ok(true)
}

/// Compact JSON rendering of the enable-state set.
pub fn enabled_to_json(entries: &[(String, String)]) -> String {
    let items: Vec<String> = entries
        .iter()
        .map(|(service, runlevel)| {
            format!(
                "{{\"service\":\"{}\",\"runlevel\":\"{}\"}}",
                json_escape(service),
                json_escape(runlevel)
            )
        })
        .collect();
    format!("{{\"enabled\":[{}]}}", items.join(","))
}

/// Render a standalone OpenRC service script from explicit parts; this is
/// the library form of the CLI `render-script` command.
pub fn render_script(name: &str, cmd_path: &str, desc: &str) -> Result<String, InitOpenrcError> {
    let stem = service_name(name)?;
    if !cmd_path.starts_with('/') || cmd_path.contains('\n') {
        return Err(InitOpenrcError::Semantic(format!(
            "command must be an absolute path: '{cmd_path}'"
        )));
    }
    Ok(format!(
        "#!/sbin/openrc-run\n\n\
name=\"{stem}\"\n\
description=\"{desc}\"\n\
command=\"{cmd_path}\"\n\
command_background=true\n\
pidfile=\"/run/${{RC_SVCNAME}}.pid\"\n\n\
depend() {{\n\
\tneed net\n\
}}\n"
    ))
}

/// Validate the header of an OpenRC service script.
pub fn validate_script(text: &str) -> Result<(), InitOpenrcError> {
    let first = text.lines().next().unwrap_or_default().trim();
    if first != "#!/sbin/openrc-run" {
        return Err(InitOpenrcError::Semantic(
            "missing '#!/sbin/openrc-run' shebang".to_string(),
        ));
    }
    if !text.contains("command=") {
        return Err(InitOpenrcError::Semantic(
            "missing command= declaration".to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNIT: &str = "\
[Unit]
Description=SigmaOS agent supervisor
After=network.target sigma-agent-logger.service

[Service]
ExecStart=/usr/bin/sigmaos-agent --foreground 'quoted arg'
Restart=on-failure
User=sigma-agent
WorkingDirectory=/var/lib/sigma-agent
Environment=SIGMAOS_AGENT_MODE=foreground
Environment=LOG_LEVEL=debug

[Install]
WantedBy=multi-user.target sigma-agent.target
";

    fn tmp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "sigmaos-init-openrc-tests-{}-{}",
            std::process::id(),
            tag
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp root");
        dir
    }

    #[test]
    fn parse_unit_extracts_every_supported_field_aaa() {
        // Arrange
        // Act
        let unit = parse_unit("sigma-agent.service", UNIT).expect("parse");
        // Assert
        assert_eq!(
            unit.description.as_deref(),
            Some("SigmaOS agent supervisor")
        );
        assert_eq!(
            unit.exec_start.as_deref(),
            Some(
                &[
                    "/usr/bin/sigmaos-agent".to_string(),
                    "--foreground".to_string(),
                    "quoted arg".to_string()
                ][..]
            )
        );
        assert_eq!(unit.restart.as_deref(), Some("on-failure"));
        assert_eq!(unit.user.as_deref(), Some("sigma-agent"));
        assert_eq!(
            unit.wanted_by,
            vec!["multi-user.target", "sigma-agent.target"]
        );
    }

    #[test]
    fn parse_unit_rejects_malformed_line_aaa() {
        // Arrange
        let text = "[Unit]\nDescription missing separator\n";
        // Act
        let err = parse_unit("broken.service", text).unwrap_err();
        // Assert
        assert!(matches!(err, InitOpenrcError::Parse(_)), "{err}");
    }

    #[test]
    fn parse_unit_rejects_unknown_restart_policy_aaa() {
        // Arrange
        let text = "[Service]\nExecStart=/usr/bin/true\nRestart=sometimes\n";
        // Act
        let err = parse_unit("broken.service", text).unwrap_err();
        // Assert
        assert!(matches!(err, InitOpenrcError::Semantic(_)), "{err}");
    }

    #[test]
    fn unit_to_openrc_emits_script_and_runlevel_memberships_aaa() {
        // Arrange
        let unit = parse_unit("sigma-agent.service", UNIT).expect("parse");
        // Act
        let files = unit_to_openrc(&unit).expect("translate");
        // Assert
        let paths: Vec<&str> = files.files.iter().map(|(p, _)| p.as_str()).collect();
        assert!(paths.contains(&"init.d/sigma-agent"));
        assert!(paths.contains(&"runlevels/default/sigma-agent"));
        assert!(paths.contains(&"runlevels/sigma-agent/sigma-agent"));
        let script = &files
            .files
            .iter()
            .find(|(p, _)| p == "init.d/sigma-agent")
            .expect("script entry")
            .1;
        assert!(script.starts_with("#!/sbin/openrc-run"));
        assert!(script.contains("command=\"/usr/bin/sigmaos-agent\""));
        assert!(script.contains("command_args=\"'--foreground' 'quoted arg'\""));
        assert!(script.contains("command_user='sigma-agent'"));
        assert!(script.contains("directory='/var/lib/sigma-agent'"));
        assert!(script.contains("supervisor=supervise-daemon"));
        assert!(script.contains("export LOG_LEVEL='debug'"));
        assert!(script.contains("\tneed net sigma-agent-logger\n"));
        assert!(files.to_json().contains("\"unit\":\"sigma-agent.service\""));
    }

    #[test]
    fn unit_to_openrc_requires_exec_start_aaa() {
        // Arrange
        let unit = SystemdUnit {
            name: "sigma-agent.service".to_string(),
            description: None,
            exec_start: None,
            restart: None,
            user: None,
            working_directory: None,
            wanted_by: Vec::new(),
            environment: Vec::new(),
            after: Vec::new(),
        };
        // Act
        let err = unit_to_openrc(&unit).unwrap_err();
        // Assert
        assert!(matches!(err, InitOpenrcError::Semantic(_)), "{err}");
    }

    #[test]
    fn service_and_runlevel_names_reject_traversal_shapes_aaa() {
        // Arrange / Act / Assert
        assert!(service_name("../escape.service").is_err());
        assert!(service_name("has space.service").is_err());
        assert!(target_runlevel("../boot").is_err());
        assert_eq!(
            target_runlevel("multi-user.target").expect("map"),
            "default"
        );
        assert_eq!(target_runlevel("network.target").expect("map"), "boot");
    }

    #[test]
    fn write_openrc_files_is_atomic_and_dry_run_safe_aaa() {
        // Arrange
        let root = tmp_root("write");
        let unit = parse_unit("sigma-agent.service", UNIT).expect("parse");
        let files = unit_to_openrc(&unit).expect("translate");
        // Act
        write_openrc_files(&root, &files, false).expect("write");
        // Assert
        let script = root.join("init.d/sigma-agent");
        assert!(script.is_file());
        assert!(root
            .join("runlevels/default/sigma-agent")
            .symlink_metadata()
            .is_ok());
        assert!(
            fs::read_link(root.join("runlevels/default/sigma-agent"))
                .expect("link target")
                .to_string_lossy()
                == "/etc/init.d/sigma-agent"
        );
        let dry_root = tmp_root("write-dry");
        write_openrc_files(&dry_root, &files, true).expect("dry run");
        assert!(!dry_root.join("init.d/sigma-agent").exists());
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&dry_root);
    }

    #[test]
    fn set_enabled_toggles_membership_idempotently_and_rejects_unsafe_ids_aaa() {
        // Arrange
        let root = tmp_root("enable");
        // Act
        assert!(set_enabled(
            &root,
            "sigma-agent.service",
            "multi-user.target",
            true,
            false
        )
        .expect("enable"));
        assert!(!set_enabled(
            &root,
            "sigma-agent.service",
            "multi-user.target",
            true,
            false
        )
        .expect("re-enable"));
        // Assert
        let entries = read_enabled(&root).expect("read");
        assert_eq!(
            entries,
            vec![("sigma-agent".to_string(), "default".to_string())]
        );
        assert!(enabled_to_json(&entries).contains("\"service\":\"sigma-agent\""));
        assert!(set_enabled(&root, "../escape.service", "multi-user.target", true, false).is_err());
        assert!(set_enabled(&root, "sigma-agent.service", "../boot.target", true, false).is_err());
        assert!(set_enabled(
            &root,
            "sigma-agent.service",
            "multi-user.target",
            false,
            false
        )
        .expect("disable"));
        assert!(read_enabled(&root).expect("reread").is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn render_and_validate_script_contract_aaa() {
        // Arrange / Act
        let rendered = render_script("sigma-demo", "/usr/bin/sigma-demo", "Demo").expect("render");
        let validated = validate_script(&rendered);
        let rejected = validate_script("#!/bin/sh\nexit 0\n");
        // Assert
        assert!(rendered.starts_with("#!/sbin/openrc-run"));
        assert!(validated.is_ok());
        assert!(rejected.is_err());
    }
}
