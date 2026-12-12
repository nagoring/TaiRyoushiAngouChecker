//! Verify an already downloaded updater artifact against the embedded release key.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 4 {
        return Err("Usage: verify_update PACKAGE SIGNATURE VERSION".into());
    }
    let bytes = std::fs::read(&args[1])?;
    let signature = std::fs::read_to_string(&args[2])?;
    quantum_check_lib::updates::verify(
        &bytes,
        &signature,
        &args[3],
        quantum_check_lib::updates::PUBLIC_KEY,
    )?;
    let temp = tempfile::tempdir()?;
    #[cfg(windows)]
    quantum_check_lib::updates::package::windows(&bytes, temp.path(), &args[3])?;
    #[cfg(target_os = "macos")]
    {
        let app = quantum_check_lib::updates::package::macos(&bytes, temp.path())?;
        let result = std::process::Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(app)
            .output()?;
        if !result.status.success() {
            return Err("Updater application code signature is invalid".into());
        }
    }
    println!("Update signature, version and package contents verified");
    Ok(())
}
