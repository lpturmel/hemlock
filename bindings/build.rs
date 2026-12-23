use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=core");
    println!("cargo:rerun-if-env-changed=BLOOD");
    let blood = env::var_os("BLOOD").map(PathBuf::from).unwrap_or_else(|| {
        let local = PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".blood/bin/blood");
        if local.is_file() {
            local
        } else {
            "blood".into()
        }
    });
    if blood.is_absolute() {
        println!("cargo:rerun-if-changed={}", blood.display());
    }
    assert_eq!(
        env::var("HOST").unwrap(),
        env::var("TARGET").unwrap(),
        "Hemlock builds for the host architecture"
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // Keep the compiler store out of read-only dependency checkouts and avoid
    // pulling in desktop packages or their platform dependencies for C hosts.
    let core = out.join("core");
    fs::create_dir_all(&core).unwrap();
    for file in fs::read_dir(&core).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|e| e == "blood") {
            fs::remove_file(path).unwrap();
        }
    }
    for file in fs::read_dir("core").unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|e| e == "blood") {
            fs::copy(&path, core.join(path.file_name().unwrap())).unwrap();
        }
    }
    let status = Command::new(&blood)
        .current_dir(&core)
        .args([
            "build",
            "hemlock",
            "--release",
            "--emit",
            "staticlib",
            "--emit-header",
            "../hemlock.h",
            "-o",
            "../libhemlock.a",
        ])
        .status()
        .expect("install Blood 0.0.19 or set BLOOD to the absolute path of the compiler");
    assert!(status.success(), "Blood failed to compile the Hemlock core");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=hemlock");
}
