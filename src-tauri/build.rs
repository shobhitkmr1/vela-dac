use std::{env, fs, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=plugin/lib.rs");
    println!("cargo:rerun-if-changed=src/dsp/dynamics.rs");
    fs::create_dir_all("target").expect("Vela build directory");
    let status = Command::new(env::var_os("RUSTC").expect("Rust compiler"))
        .args([
            "--edition=2021",
            "--crate-name",
            "vela_dynamics",
            "--crate-type",
            "cdylib",
            "-C",
            "opt-level=3",
            "-C",
            "panic=abort",
            "-C",
            "strip=symbols",
            "--target",
            &env::var("TARGET").unwrap(),
            "plugin/lib.rs",
            "-o",
            "target/VelaDynamics050.dll",
        ])
        .status()
        .expect("Build Vela Dynamics");
    assert!(status.success(), "Vela Dynamics compilation failed");
    tauri_build::build()
}
