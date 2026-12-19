// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
#![deny(clippy::all)]
//! sigmaos-init-openrc — OpenRC service script generator and validator.

use std::env;
use std::fs;
use std::process::ExitCode;

const USAGE: &str = "usage: sigmaos-init-openrc <command> [args]\n\
commands:\n\
  render-script <name> <command-path> [description]  emit /etc/init.d/ OpenRC script\n\
  validate <file>                                    validate OpenRC script header\n\
  default-runlevel                                   print default runlevel";

fn render_script(name: &str, cmd_path: &str, desc: &str) -> Result<String, String> {
    if name.trim().is_empty() || name.contains(['/', ' ', '\n']) {
        return Err(format!("invalid service name '{name}'"));
    }
    if !cmd_path.starts_with('/') || cmd_path.contains('\n') {
        return Err(format!("command must be an absolute path: '{cmd_path}'"));
    }
    Ok(format!(
        "#!/sbin/openrc-run\n\n\
name=\"{name}\"\n\
description=\"{desc}\"\n\
command=\"{cmd_path}\"\n\
command_background=true\n\
pidfile=\"/run/${{RC_SVCNAME}}.pid\"\n\n\
depend() {{\n\
\tneed net\n\
}}\n"
    ))
}

fn validate_script(text: &str) -> Result<(), String> {
    let first = text.lines().next().unwrap_or_default().trim();
    if first != "#!/sbin/openrc-run" {
        return Err("missing '#!/sbin/openrc-run' shebang".to_string());
    }
    if !text.contains("command=") {
        return Err("missing command= declaration".to_string());
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match cmd {
        "-h" | "--help" => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        "default-runlevel" => {
            println!("default");
            ExitCode::SUCCESS
        }
        "render-script" => {
            if args.len() < 3 {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
            let desc = args.get(3).map(String::as_str).unwrap_or("SigmaOS Service");
            match render_script(&args[1], &args[2], desc) {
                Ok(s) => {
                    print!("{s}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("sigmaos-init-openrc: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "validate" => {
            let Some(file) = args.get(1) else {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            };
            let text = match fs::read_to_string(file) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("sigmaos-init-openrc: {file}: {e}");
                    return ExitCode::FAILURE;
                }
            };
            match validate_script(&text) {
                Ok(()) => {
                    println!("valid: {file}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("sigmaos-init-openrc: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        other => {
            eprintln!("sigmaos-init-openrc: unknown command '{other}'");
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
