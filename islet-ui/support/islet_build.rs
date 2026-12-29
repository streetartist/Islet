//! Build-time helper. Uses only the Rust standard library. If the Windows
//! SDK isn't installed the same source remains usable via runtime compilation.
#[path = "material_contract.rs"]
mod contract;
use std::{
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Command,
};
fn compiler() -> Option<PathBuf> {
    if let Some(fxc) = env::var_os("ISLET_FXC") {
        return Some(fxc.into());
    }
    if !cfg!(windows) {
        return None;
    }
    for root in [
        env::var_os("WindowsSdkDir"),
        env::var_os("ProgramFiles(x86)")
            .map(|p| OsString::from(PathBuf::from(p).join("Windows Kits").join("10"))),
    ]
    .into_iter()
    .flatten()
    {
        let Ok(files) = fs::read_dir(PathBuf::from(root).join("bin")) else {
            continue;
        };
        let mut options: Vec<_> = files
            .flatten()
            .map(|f| f.path().join("x64").join("fxc.exe"))
            .filter(|p| p.is_file())
            .collect();
        options.sort();
        if let Some(path) = options.pop() {
            return Some(path);
        }
    }
    None
}
/// Compile a trusted shader relative to CARGO_MANIFEST_DIR. Use the same
/// short name in the `material!` macro.
pub fn material(name: &str, file: impl AsRef<Path>) {
    build(name, file.as_ref(), "pixel", "ps_5_0");
}
#[allow(dead_code)]
pub fn vertex() {
    build(
        "islet-vs",
        Path::new("support/vertex.hlsl"),
        "vertex",
        "vs_5_0",
    );
}
fn build(name: &str, file: &Path, entry: &str, profile: &str) {
    assert!(
        !name.is_empty()
            && name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    );
    println!("cargo:rerun-if-changed={}", file.display());
    println!("cargo:rerun-if-env-changed=ISLET_FXC");
    println!("cargo:rerun-if-env-changed=ISLET_RUNTIME_SHADERS");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let blob = out.join(format!("{name}.cso"));
    let Some(fxc) = compiler().filter(|_| {
        env::var_os("ISLET_RUNTIME_SHADERS").is_none()
            && env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
    }) else {
        fs::write(blob, []).unwrap();
        return;
    };
    let combined = out.join(format!("{name}.hlsl"));
    let shader = fs::read_to_string(file).unwrap_or_else(|e| panic!("{} {e}", file.display()));
    let source = if entry == "pixel" {
        format!("{}\n{}\n{}", contract::HEADER, shader, contract::FOOTER)
    } else {
        shader
    };
    fs::write(&combined, source).unwrap();
    let result = Command::new(fxc)
        .args(["/nologo", "/T", profile, "/E", entry, "/Ges", "/O3", "/Fo"])
        .arg(&blob)
        .arg(&combined)
        .output()
        .expect("Could not start the Windows SDK HLSL compiler");
    if !result.status.success() {
        panic!(
            "HLSL error in {}\n{}\n{}",
            file.display(),
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
    }
}
