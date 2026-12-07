// Programa de ventana: sin consola al abrirlo.
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod app;
mod convert;

use std::path::PathBuf;

pub struct Options {
    pub screenshot: Option<PathBuf>,
    pub files: Vec<PathBuf>,
}

fn parse_args() -> Options {
    let mut screenshot = None;
    let mut files = Vec::new();
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_string_lossy().as_ref() {
            "--screenshot" => screenshot = args.next().map(PathBuf::from),
            _ => files.push(PathBuf::from(arg)),
        }
    }
    Options { screenshot, files }
}

fn main() {
    if let Err(e) = app::run(parse_args()) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}
