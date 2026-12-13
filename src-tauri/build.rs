fn main() {
    println!("cargo:rerun-if-changed=native/tls.m");
    println!("cargo:rerun-if-changed=native/browser.m");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
            "aarch64" => "arm64",
            "x86_64" => "x86_64",
            _ => panic!("Unsupported macOS architecture"),
        };
        let status = std::process::Command::new("xcrun")
            .args([
                "clang",
                "-arch",
                arch,
                "-mmacosx-version-min=11.0",
                "-fobjc-arc",
                "-fblocks",
                "-Wall",
                "-Werror",
                "-c",
                "native/tls.m",
                "-o",
            ])
            .arg(out.join("tls.o"))
            .status()
            .expect("Apple Command Line Tools required");
        assert!(status.success(), "URLSession bridge compilation failed");
        let browser_status = std::process::Command::new("xcrun")
            .args([
                "clang",
                "-arch",
                arch,
                "-mmacosx-version-min=11.0",
                "-fobjc-arc",
                "-fblocks",
                "-Wall",
                "-Werror",
                "-c",
                "native/browser.m",
                "-o",
            ])
            .arg(out.join("browser.o"))
            .status()
            .expect("Apple Command Line Tools required");
        assert!(
            browser_status.success(),
            "Browser launch bridge compilation failed"
        );
        let status = std::process::Command::new("ar")
            .arg("crs")
            .arg(out.join("libqc_tls.a"))
            .arg(out.join("tls.o"))
            .arg(out.join("browser.o"))
            .status()
            .expect("ar required");
        assert!(status.success(), "URLSession bridge archive failed");
        println!("cargo:rustc-link-search=native={}", out.display());
        println!("cargo:rustc-link-lib=static=qc_tls");
        println!("cargo:rustc-link-lib=framework=Foundation");
        println!("cargo:rustc-link-lib=framework=AppKit");
        println!("cargo:rustc-link-lib=framework=Security");
    }
    #[cfg(feature = "desktop")]
    tauri_build::build()
}
