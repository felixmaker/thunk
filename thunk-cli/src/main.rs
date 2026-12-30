use clap::Parser;

fn main() {
    let args = thunk_cli::normalize_args(std::env::args_os());
    if let Err(err) = thunk_cli::ThunkCli::parse_from(args).run() {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}
