use serde_json::json;
use std::{
    io::{self, Read},
    process::ExitCode,
};

const HELP: &str = "ZingAlo — Rust protocol primitives\n\nUsage: zingalo <url-params|split-key|error-code> '<JSON>'\n       zingalo <command> -   # JSON from stdin\n\nThis build validates protocol helpers only. Account login and messaging are not implemented yet.\n";

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args == ["--help"] || args == ["-h"] {
        print!("{HELP}");
        return Ok(());
    }
    if args == ["--version"] {
        println!("zingalo {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.len() != 2 {
        return Err("Expected a command and one JSON argument; use --help".into());
    }
    let mut text = args[1].clone();
    if text == "-" {
        text.clear();
        io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| e.to_string())?;
    }
    let argument = serde_json::from_str(&text).map_err(|e| format!("Invalid JSON: {e}"))?;
    let output = zingalo::dispatch(&args[0], zingalo::javascript_json(argument))?;
    println!("{}", json!({"ok": output}));
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}", json!({"error":error}));
            ExitCode::FAILURE
        }
    }
}
