use std::env;
use std::fs::File;
use std::io::{self, BufReader, Write};
use std::process::ExitCode;

use jptr_core::{parse_pointer, resolve, Json, Parser};

const USAGE: &str = "usage: jptr <document.json> <pointer> [--raw]";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let _ = writeln!(io::stderr(), "jptr: {}", message);
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let path = args.next().ok_or_else(|| USAGE.to_string())?;
    if path == "-h" || path == "--help" {
        println!("{}", USAGE);
        return Ok(());
    }
    let pointer = args.next().ok_or_else(|| USAGE.to_string())?;
    let mut raw = false;
    for flag in args {
        match flag.as_str() {
            "--raw" => raw = true,
            other => return Err(format!("unknown flag `{}`", other)),
        }
    }

    let file = File::open(&path).map_err(|err| format!("{}: {}", path, err))?;
    let mut parser = Parser::new(BufReader::new(file));
    let document = parser
        .parse_document()
        .map_err(|err| format!("{}: {}", path, err))?;
    let tokens = parse_pointer(&pointer).map_err(|err| err.to_string())?;
    let value = resolve(&document, &tokens).map_err(|err| err.to_string())?;

    let stdout = io::stdout();
    let mut out = stdout.lock();
    let line = match (raw, value) {
        (true, Json::String(text)) => text.clone(),
        _ => value.to_string(),
    };
    writeln!(out, "{}", line).map_err(|err| err.to_string())
}
