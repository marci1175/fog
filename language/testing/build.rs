fn main()
{
    println!(
        "cargo:rustc-env=BUILD_TIMESTAMP={}",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
    );

    // Check the folder names in the destination folder containing all the folder and generate a .gitignore so that we wont commit the test project's output
}
