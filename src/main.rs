// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
#![deny(clippy::all)]
//! CLI entrypoint for `sigmaos-init-openrc`.

use sigmaos_init_openrc_lib::{
    enabled_to_json, parse_unit, read_enabled, render_script, set_enabled, unit_to_openrc,
    validate_script, write_openrc_files,
};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

const USAGE: &str = "sigmaos-init-openrc — systemd-unit to OpenRC service translation\n\
usage:\n\
  sigmaos-init-openrc convert --unit FILE --out DIR [--json] [--dry-run]\n\
  sigmaos-init-openrc enable --unit NAME --target TARGET [--state DIR] [--json] [--dry-run]\n\
  sigmaos-init-openrc disable --unit NAME --target TARGET [--state DIR] [--json] [--dry-run]\n\
  sigmaos-init-openrc is-enabled --unit NAME --target TARGET [--state DIR] [--json]\n\
  sigmaos-init-openrc render-script <name> <command-path> [description]\n\
  sigmaos-init-openrc validate <file>\n\
  sigmaos-init-openrc default-runlevel\n\
  sigmaos-init-openrc --help | --version";

fn usage_error(message: &str) -> ExitCode {
    eprintln!("sigmaos-init-openrc: {message}\n{USAGE}");
    ExitCode::from(2)
}

fn fail(message: String) -> ExitCode {
    eprintln!("sigmaos-init-openrc: {message}");
    ExitCode::FAILURE
}

fn value_of(name: &str, args: &[String], index: &mut usize) -> Result<String, ExitCode> {
    if let Some(value) = args[*index].strip_prefix(&format!("--{name}=")) {
        return Ok(value.to_string());
    }
    *index += 1;
    match args.get(*index) {
        Some(v) if !v.starts_with("--") => Ok(v.clone()),
        _ => Err(usage_error(&format!("--{name} requires a value"))),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "-V" || a == "--version") {
        println!("sigmaos-init-openrc {VERSION}");
        return ExitCode::SUCCESS;
    }
    let Some(command) = args.first().cloned() else {
        return usage_error("no command given");
    };
    let flags = &args[1..];

    let mut unit: Option<String> = None;
    let mut out: Option<PathBuf> = None;
    let mut target: Option<String> = None;
    let mut state = PathBuf::from("/etc/runlevels");
    let mut json = false;
    let mut dry_run = false;

    let mut i = 0;
    while i < flags.len() {
        let flag = flags[i].clone();
        match flag.as_str() {
            "--unit" => match value_of("--unit", flags, &mut i) {
                Ok(v) => unit = Some(v),
                Err(code) => return code,
            },
            "--out" => match value_of("--out", flags, &mut i) {
                Ok(v) => out = Some(PathBuf::from(v)),
                Err(code) => return code,
            },
            "--target" => match value_of("--target", flags, &mut i) {
                Ok(v) => target = Some(v),
                Err(code) => return code,
            },
            "--state" => match value_of("--state", flags, &mut i) {
                Ok(v) => state = PathBuf::from(v),
                Err(code) => return code,
            },
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            other => {
                if command != "render-script" && command != "validate" {
                    return usage_error(&format!("unknown flag '{other}'"));
                }
            }
        }
        i += 1;
    }

    match command.as_str() {
        "convert" => {
            let Some(unit_path) = unit else {
                return usage_error("convert requires --unit FILE");
            };
            let Some(out_dir) = out else {
                return usage_error("convert requires --out DIR");
            };
            let text = match fs::read_to_string(&unit_path) {
                Ok(t) => t,
                Err(e) => return fail(format!("cannot read unit {unit_path}: {e}")),
            };
            let name = unit_path
                .rsplit('/')
                .next()
                .unwrap_or(unit_path.as_str())
                .to_string();
            let parsed = match parse_unit(&name, &text) {
                Ok(p) => p,
                Err(e) => return fail(e.to_string()),
            };
            let files = match unit_to_openrc(&parsed) {
                Ok(f) => f,
                Err(e) => return fail(e.to_string()),
            };
            if dry_run {
                if json {
                    println!("{}", files.to_json());
                } else {
                    println!(
                        "dry-run: {} files planned under {}",
                        files.files.len(),
                        out_dir.display()
                    );
                }
                return ExitCode::SUCCESS;
            }
            if let Err(e) = write_openrc_files(&out_dir, &files, false) {
                return fail(e.to_string());
            }
            if json {
                println!("{}", files.to_json());
            } else {
                println!("converted {} -> {} files", parsed.name, files.files.len());
            }
            ExitCode::SUCCESS
        }
        "enable" | "disable" => {
            let Some(unit_name) = unit else {
                return usage_error(&format!("{command} requires --unit NAME"));
            };
            let Some(target_name) = target else {
                return usage_error(&format!("{command} requires --target TARGET"));
            };
            let enabled = command == "enable";
            match set_enabled(&state, &unit_name, &target_name, enabled, dry_run) {
                Ok(changed) => {
                    if json {
                        println!(
                            "{}",
                            enabled_to_json(&read_enabled(&state).unwrap_or_default())
                        );
                    } else {
                        println!(
                            "{command} {}: {}",
                            unit_name,
                            if changed { "changed" } else { "unchanged" }
                        );
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e.to_string()),
            }
        }
        "is-enabled" => {
            let Some(unit_name) = unit else {
                return usage_error("is-enabled requires --unit NAME");
            };
            let Some(target_name) = target else {
                return usage_error("is-enabled requires --target TARGET");
            };
            let entries = match read_enabled(&state) {
                Ok(e) => e,
                Err(e) => return fail(e.to_string()),
            };
            let stem = unit_name.strip_suffix(".service").unwrap_or(&unit_name);
            let runlevel = sigmaos_init_openrc_lib::target_runlevel(&target_name)
                .unwrap_or_else(|_| target_name.to_string());
            let present = entries
                .iter()
                .any(|(service, level)| service == stem && *level == runlevel);
            if json {
                println!("{{\"unit\":\"{unit_name}\",\"target\":\"{target_name}\",\"enabled\":{present}}}");
            } else {
                println!("{present}");
            }
            if present {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        "render-script" => {
            let Some(name) = flags.first().cloned() else {
                return usage_error("render-script requires a service name");
            };
            let Some(cmd_path) = flags.get(1).cloned() else {
                return usage_error("render-script requires a command path");
            };
            let desc = flags
                .get(2)
                .cloned()
                .unwrap_or_else(|| "SigmaOS Service".to_string());
            match render_script(&name, &cmd_path, &desc) {
                Ok(s) => {
                    print!("{s}");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e.to_string()),
            }
        }
        "validate" => {
            let Some(file) = flags.first().cloned() else {
                return usage_error("validate requires a file");
            };
            let text = match fs::read_to_string(&file) {
                Ok(t) => t,
                Err(e) => return fail(format!("cannot read {file}: {e}")),
            };
            match validate_script(&text) {
                Ok(()) => {
                    println!("valid: {file}");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e.to_string()),
            }
        }
        "default-runlevel" => {
            println!("default");
            ExitCode::SUCCESS
        }
        other => usage_error(&format!("unknown command '{other}'")),
    }
}
