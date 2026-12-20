use crate::cli::clap::Parser;
use common::{clap, strum};
use std::path::PathBuf;
use strum::Display;

#[derive(Parser, Debug)]
#[command(version, about, long_about)]
pub struct TesterArguments
{
    #[command(subcommand)]
    pub command: CliCommand,

    #[arg(long, default_value_t = false)]
    pub release: bool,
}

#[derive(Clone, Debug, Display, clap::Subcommand, PartialEq, Eq)]
pub enum CliCommand
{
    /// Runs the testing suite according to the .schema file passed in.
    Run
    {
        #[arg(
            long,
            help = "The path to the .schema file this tester will use.",
            default_value = ".schema"
        )]
        schema: PathBuf,
    },
    /// Updates the exepcted results of the tests by running them and saving them as the correct output.
    Update
    {
        #[arg(
            long,
            help = "The path to the .schema file this tester will use.",
            default_value = ".schema"
        )]
        schema: PathBuf,
    },
    /// Generates a .schema file from the folder passed in.
    Generate
    {
        #[arg(
            long,
            help = "The path to the folder this tester will generate the schema file from."
        )]
        directory: PathBuf,
    },

    /// Display which build date and version of fog this tester is running underneath.
    Version,

    /// Removes artifacts from the output folder specified in the .schema file.
    Clean
    {
        #[arg(
            long,
            help = "The path to the .schema file this tester will use.",
            default_value = ".schema"
        )]
        schema: PathBuf,
    },
    /// Lists the available tests from the .schema file.
    List
    {
        #[arg(
            long,
            help = "The path to the .schema file this tester will use.",
            default_value = ".schema"
        )]
        schema: PathBuf,
    },
}
