mod app;
mod config;
mod diff;
mod glab;
mod markdown;
mod mr;
mod syntax_text;
mod terminal_theme;
mod tui;

use config::Config;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("crev {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    let config = match Config::from_args(args) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("error: {error}");
            std::process::exit(1);
        }
    };

    if let Err(error) = app::run(config) {
        eprintln!("error: {error:#}");
        std::process::exit(1);
    }
}
