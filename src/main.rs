use std::fs;
use std::io::{self, Read, Write};
use std::process;

fn main() {
    if let Err(err) = run() {
        eprintln!("ferrugo: {err}");
        process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut input: Option<String> = None;
    let mut output: Option<String> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_usage();
                return Ok(());
            }
            "-o" | "--output" => {
                output = Some(
                    args.next()
                        .ok_or_else(|| format!("missing path after `{arg}`"))?,
                );
            }
            "-" => {
                if input.is_some() {
                    return Err("multiple input files provided".to_string());
                }
                input = Some("-".to_string());
            }
            s if s.starts_with('-') => {
                return Err(format!("unknown option `{s}` (use --help)"));
            }
            path => {
                if input.is_some() {
                    return Err(format!("unexpected extra argument `{path}`"));
                }
                input = Some(path.to_string());
            }
        }
    }

    let json = match input.as_deref() {
        None | Some("-") => {
            let mut buf = String::new();
            io::stdin()
                .read_to_string(&mut buf)
                .map_err(|e| format!("failed to read stdin: {e}"))?;
            buf
        }
        Some(path) => {
            fs::read_to_string(path).map_err(|e| format!("failed to read `{path}`: {e}"))?
        }
    };

    let go = ferrugo::transpile_json(&json)?;

    match output {
        None => {
            io::stdout()
                .write_all(go.as_bytes())
                .map_err(|e| format!("failed to write stdout: {e}"))?;
        }
        Some(path) => {
            fs::write(&path, go).map_err(|e| format!("failed to write `{path}`: {e}"))?;
        }
    }
    Ok(())
}

fn print_usage() {
    println!(
        "\
ferrugo - Rust-to-Go transpiler from Charon ULLBC

Usage:
  ferrugo [INPUT] [-o OUTPUT]

Arguments:
  INPUT               Path to Charon .ullbc JSON file (reads stdin if omitted or `-`)

Options:
  -o, --output PATH   Write Go output to PATH (writes stdout if omitted)
  -h, --help          Show this help"
    );
}
