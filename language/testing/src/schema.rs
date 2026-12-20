use std::{collections::HashMap, path::PathBuf};

/// The complete schema of the whole testing unit.
/// This file specifies everrthing needed to run these tests on the provided source codes.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct TestingSchema
{
    pub out_dir: PathBuf,
    pub tests: HashMap<PathBuf, Vec<Testcase>>,
}

/// Implements a way to display the tree-like structure of a folder of tests. Each group (folder) of tests can be renamed.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct Testcase
{
    pub path: PathBuf,
    pub expected_output: ExpectedOutput,
    pub options: TestOptions,
}

/// Describes how far the compiler handles the source code.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, Default)]
pub enum TestOptions
{
    TokenizerOnly,
    ParserOnly,

    #[default]
    Full,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct ExpectedOutput
{
    pub stderr: Option<String>,
    pub stdout: String,
}
