use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/axis.ico");
    println!("cargo:rerun-if-changed=assets/axis.rc");
    let kits = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let compiler = kits
        .read_dir()
        .unwrap()
        .flatten()
        .map(|d| d.path().join("x64/rc.exe"))
        .filter(|f| f.is_file())
        .max()
        .expect("Windows 10+ SDK is required");
    let res = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("axis.res");
    let status = Command::new(compiler)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg("assets/axis.rc")
        .status()
        .expect("rc.exe");
    assert!(status.success());
    println!("cargo:rustc-link-arg={}", res.display());
}
