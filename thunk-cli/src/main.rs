use clap::Parser;

fn main() {
    if let Err(err) = thunk_cli::ThunkCli::parse().run() {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}
