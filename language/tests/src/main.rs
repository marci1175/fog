use std::env;

use common::{clap::Parser, tracing::{Level, info}, tracing_subscriber};

use crate::cli::{CliCommand, TesterArguments};

pub mod cli;

fn main() -> anyhow::Result<()>
{
    // Enable the display of traces
    tracing_subscriber::fmt()
        .with_max_level(Level::DEBUG)
        .init();

    // Get current working directory so that this binary can be used as a cli
    let current_working_dir = env::current_dir()?;
    
    let arguments = TesterArguments::parse();

    match arguments.command {
        CliCommand::Run { schema } => todo!(),
        CliCommand::Update { schema } => todo!(),
        CliCommand::Generate { directory } => todo!(),
        CliCommand::Version => {
            info!("Fog compiler version: {}, build date: {}", common::FOG_VERSION, env!("BUILD_TIMESTAMP"));
        },
        CliCommand::Clean => todo!(),
        CliCommand::List { schema } => todo!(),
    }

    Ok(())
}
