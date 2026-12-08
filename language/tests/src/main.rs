use std::{fs, path::PathBuf};

fn main() -> anyhow::Result<()>
{
    println!("Fog language testing suite");

    // Read how many project folders we've got in the `test_projects` folder
    let mut paths: Vec<PathBuf> = Vec::new();
    let tests = fs::read_dir(PathBuf::new().join("test_projects"))?;

    for folder in tests {
        let entry = folder?;
        let file_type = entry.file_type()?;

        if file_type.is_dir() {
            // We should check later whether its actially a valid project folder
            paths.push(entry.path());
        }
    }

    return Ok(());
}
