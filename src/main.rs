#![forbid(unsafe_code)]
//! SigmaOS-command-completion — generate/install bash completions.
//!
//! Commands:
//!   completion generate TOOL [--help-file FILE]
//!   completion install TOOL --help-file FILE [--dir DIR]
//!   completion uninstall TOOL [--dir DIR]
//!   completion list [--dir DIR]
//!
//! `install` runs `TOOL --help` itself when no help source is given.
//! Dir: `--dir`, `$SIGMAOS_COMPLETION_DIR`, else XDG completions dir.

use std::path::PathBuf;
use std::process::{Command, ExitCode};

use command_completion::{default_dir, install, installed, parse_help, uninstall};

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("sigmaos-command-completion: {msg}");
    ExitCode::FAILURE
}

const USAGE: &str = "usage: sigmaos-command-completion <command>\n\
         \n\
         commands:\n\
         \x20 generate TOOL --help-file FILE\n\
         \x20 install TOOL [--help-file FILE] [--dir DIR]\n\
         \x20 uninstall TOOL [--dir DIR]\n\
         \x20 list [--dir DIR]";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

/// Find `--flag VALUE` or `--flag=VALUE` style args.
fn flag_value(args: &[String], flag: &str) -> Option<String> {
    for (i, a) in args.iter().enumerate() {
        if a == flag {
            return args.get(i + 1).cloned();
        }
        if let Some(v) = a.strip_prefix(&format!("{flag}=")) {
            return Some(v.to_string());
        }
    }
    None
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

/// Get help text: explicit file, else run `tool --help`.
fn help_text(tool: &str, args: &[String]) -> Result<String, String> {
    if let Some(f) = flag_value(args, "--help-file") {
        return std::fs::read_to_string(&f).map_err(|e| format!("read {f}: {e}"));
    }
    let out = Command::new(tool)
        .arg("--help")
        .output()
        .map_err(|e| format!("run `{tool} --help`: {e}"))?;
    if !out.status.success() {
        return Err(format!("`{tool} --help` exited {}", out.status));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" {
        help();
    }
    let cmd = args[0].as_str();
    let rest = &args[1..];

    match cmd {
        "generate" => {
            let Some(tool) = rest.first() else { usage() };
            match help_text(tool, &rest[1..]).and_then(|h| {
                parse_help(tool, &h)
                    .map(|c| command_completion::render_bash(&c))
                    .map_err(|e| e.to_string())
            }) {
                Ok(bash) => {
                    print!("{bash}");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        "install" => {
            let Some(tool) = rest.first() else { usage() };
            let dir = flag_value(&rest[1..], "--dir")
                .map(PathBuf::from)
                .unwrap_or_else(default_dir);
            match help_text(tool, &rest[1..])
                .and_then(|h| parse_help(tool, &h).map_err(|e| e.to_string()))
                .and_then(|spec| install(&dir, &spec).map_err(|e| e.to_string()))
            {
                Ok(p) => {
                    println!("installed {}", p.display());
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        "uninstall" => {
            let Some(tool) = rest.first() else { usage() };
            let dir = flag_value(&rest[1..], "--dir")
                .map(PathBuf::from)
                .unwrap_or_else(default_dir);
            match uninstall(&dir, tool) {
                Ok(()) => {
                    println!("removed completion for {tool}");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        "list" => {
            let dir = flag_value(rest, "--dir")
                .map(PathBuf::from)
                .unwrap_or_else(default_dir);
            match installed(&dir) {
                Ok(names) => {
                    for n in names {
                        println!("{n}");
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        _ if has_flag(rest, "--help") => usage(),
        _ => usage(),
    }
}
