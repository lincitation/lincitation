use std::io::Write as _;

use anyhow::Result;
use clap::Parser;
use env_logger::Builder;
use env_logger::Target;
use log::LevelFilter;

use lincitation::cmd::handler::Handler as _;
use lincitation::cmd::server_cli::ServerCli;

#[derive(Parser)]
#[command(arg_required_else_help(true), version, about, long_about = None)]
struct Cli {
    #[command(flatten)]
    server_cli: ServerCli,
}

#[tokio::main]
async fn main() -> Result<()> {
    Builder::new()
        .filter_level(LevelFilter::Error)
        .format(|buffer, record| writeln!(buffer, "{}", record.args()))
        .target(Target::Stderr)
        .init();

    Cli::parse().server_cli.handle().await
}
