use std::{collections::HashMap, env, fs, path::PathBuf};

use common::{
    clap::Parser,
    compiler::ProjectConfig,
    items::OrdSet,
    serde_json,
    tracing::{Level, info},
    tracing_subscriber,
};
use compiler::CompilerInstance;

use crate::{
    cli::{CliCommand, TesterArguments},
    schema::{Testcase, TestingSchema},
};

pub mod cli;
pub mod schema;

fn main() -> anyhow::Result<()>
{
    // Enable the display of traces
    tracing_subscriber::fmt()
        .with_max_level(Level::DEBUG)
        .init();

    // Get current working directory so that this binary can be used as a cli
    let current_working_dir = env::current_dir()?;
    let arguments = TesterArguments::parse();

    let mut compiler = CompilerInstance {
        is_release: arguments.release,
        config: ProjectConfig {
            build_path: current_working_dir.join("out"),
            ..Default::default()
        },
        root_dir: PathBuf::new(),
        enabled_features: OrdSet::new(),
    };

    match arguments.command {
        CliCommand::Run { schema } => {
            let _absolute_path = current_working_dir.join(schema);
        },
        CliCommand::Update { schema } => {
            let _absolute_path = current_working_dir.join(schema);
        },
        CliCommand::Generate { directory } => {
            let absolute_path = current_working_dir.join(&directory);
            let mut tests: HashMap<PathBuf, Vec<Testcase>> = HashMap::new();

            extract_tests(&mut compiler, absolute_path, &mut tests)?;

            // Create a new valid schema instance
            let schema = TestingSchema {
                out_dir: compiler.config.build_path,
                tests,
            };

            // Serialize the schema into json
            let file_content = serde_json::to_string(&schema)?;

            // Write it into the file
            fs::write(current_working_dir.join(".schema"), file_content)?;

            info!(
                "Successfully generated .schema file for all test cases in `{}`ms.",
                0
            )
        },
        CliCommand::Version => {
            info!(
                "Fog compiler version: {}, build date: {}",
                common::FOG_VERSION,
                env!("BUILD_TIMESTAMP")
            );
        },
        CliCommand::Clean { schema } => {
            let _absolute_path = current_working_dir.join(schema);
        },
        CliCommand::List { schema } => {
            let absolute_path = current_working_dir.join(schema);

            // Read the schema file from the provided path
            let _schema =
                serde_json::from_str::<TestingSchema>(&fs::read_to_string(absolute_path)?)?;
        },
    }

    Ok(())
}

use std::path::Path;

/// P100 function implemented by non other than claude
fn path_hash(path: &Path) -> String
{
    let mut hash: u64 = 0xcbf29ce484222325;
    for &byte in path.as_os_str().as_encoded_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}") // 16 hex chars
}

fn extract_tests(
    compiler: &mut CompilerInstance,
    base_path: std::path::PathBuf,
    tests: &mut HashMap<PathBuf, Vec<Testcase>>,
) -> Result<(), anyhow::Error>
{
    let dir = fs::read_dir(base_path)?;

    for path in dir {
        let entry = path?;
        let path = entry.path();

        // If there is a sub folder in the folder that indicates antother group of tests
        if entry.file_type()?.is_dir() {
            extract_tests(compiler, path, tests)?;
        }
        else {
            // Create testcase from file
            let testcase = create_testcase_from_file(compiler, &path)?;

            // Store the testcase entry
            match tests.get_mut(&path) {
                Some(tests) => {
                    tests.push(testcase);
                },
                None => {
                    tests.insert(path, vec![testcase]);
                },
            }
        }
    }

    Ok(())
}

pub fn create_testcase_from_file(
    compiler: &mut CompilerInstance,
    path: &PathBuf,
) -> anyhow::Result<Testcase>
{
    // Generate a hash based on the path and modify the compiler's name so that when writing the acutal LLVM-IR to dis there wont be any collisions.
    // This is extremely janky code but im planning on removing this anyway.
    compiler.config.name = path_hash(path);

    // Run the actual source file to be able to know what the expected output should be.
    let (manifest, _cache) = compiler.compile_file(path)?;

    dbg!(&manifest);

    Ok(Testcase {
        path: path.clone(),
        expected_output: todo!(),
        options: schema::TestOptions::Full,
    })
}
