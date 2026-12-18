use std::{fs, path::PathBuf};

use common::{compiler::{self, ProjectConfig}, parser, toml, tracing::{Level, error, info}, tracing_subscriber};

fn main() -> anyhow::Result<()>
{
    tracing_subscriber::fmt()
        .with_max_level(Level::DEBUG)
        .init();
    
    info!("........ Fog language testing suite ........");

    // Read how many project folders we've got in the `test_projects` folder
    let mut paths: Vec<PathBuf> = Vec::new();
    let tests = fs::read_dir(PathBuf::new().join("test_projects"))?;

    for folder in tests {
        let entry = folder?;
        let file_type = entry.file_type()?;

        if file_type.is_dir() {
            // We should check later whether its actually a valid project folder
            paths.push(entry.path());
        }
    }

    for path in paths {
        let config_path = path.join("config.toml");

        match scan_project(&config_path) {
            Ok(project) => {
                info!("Successfully found project: `{}:{}`", project.name, project.version);

                // Parse projects and produce codegens 
            },
            Err(error) => {
                error!("Error occured while scanning project `{}`: `{error}`", config_path.display());
            },
        }
    }

    info!("........ Exiting ........");

    Ok(())
}

fn scan_project(config_path: &PathBuf) -> Result<ProjectConfig, anyhow::Error> {
    // Scan for the configuration file
    let config = fs::read_to_string(config_path)?;

    // Deserialze it
    let config: ProjectConfig = toml::from_str(&config)?;

    Ok(config)
}
