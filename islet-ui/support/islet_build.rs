//! Build-time helper. Uses only the Rust standard library. If the Windows
//! SDK isn't installed the same source remains usable via runtime compilation.
#[path = "material_contract.rs"]
mod contract;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

/// 从 Windows 登记的 SDK 位置查找非系统盘安装，不依赖特定 Visual Studio 版本。
fn sdk_root() -> Option<PathBuf> {
    let reg = PathBuf::from(env::var_os("SystemRoot")?).join("System32/reg.exe");
    let result = Command::new(reg)
        .args([
            "query",
            r"HKLM\SOFTWARE\Microsoft\Windows Kits\Installed Roots",
            "/v",
            "KitsRoot10",
        ])
        .output()
        .ok()?;
    if !result.status.success() {
        return None;
    }
    // 保留目录名中的空格，忽略注册表工具输出的本地化提示。
    String::from_utf8_lossy(&result.stdout)
        .lines()
        .find_map(|line| {
            let (name, path) = line.split_once("REG_SZ")?;
            (name.trim() == "KitsRoot10").then(|| PathBuf::from(path.trim()))
        })
}

/// 选取已安装的最高 SDK 版本。按数字比较，避免版本号位数变化导致顺序错误。
fn sdk_compiler(bin: &Path) -> Option<PathBuf> {
    let direct = bin.join("fxc.exe");
    if direct.is_file() {
        return Some(direct);
    }
    fs::read_dir(bin)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let version: Vec<u32> = entry
                .file_name()
                .to_str()?
                .split('.')
                .map(str::parse)
                .collect::<Result<_, _>>()
                .ok()?;
            let exe = entry.path().join("x64/fxc.exe");
            exe.is_file().then_some((version, exe))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, exe)| exe)
        .or_else(|| {
            let exe = bin.join("x64/fxc.exe");
            exe.is_file().then_some(exe)
        })
}

/// 优先使用用户指定的编译器，其次使用开发者终端和系统安装信息。
fn compiler() -> Option<PathBuf> {
    if let Some(fxc) = env::var_os("ISLET_FXC") {
        return Some(fxc.into());
    }
    if !cfg!(windows) {
        return None;
    }
    let from_root = |root: PathBuf| sdk_compiler(&root.join("bin"));
    env::var_os("WindowsSdkDir")
        .map(PathBuf::from)
        .and_then(from_root)
        .or_else(|| sdk_root().and_then(from_root))
        .or_else(|| {
            from_root(PathBuf::from(env::var_os("ProgramFiles(x86)")?).join("Windows Kits/10"))
        })
        .or_else(|| {
            env::split_paths(&env::var_os("PATH")?)
                .filter(|dir| dir.is_absolute())
                .map(|dir| dir.join("fxc.exe"))
                .find(|exe| exe.is_file())
        })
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
/// 每次构建只探测一次编译器，所有着色器共享同一种构建策略。
fn select_compiler() -> Option<PathBuf> {
    for var in [
        "ISLET_FXC",
        "ISLET_RUNTIME_SHADERS",
        "ISLET_REQUIRE_PRECOMPILED_SHADERS",
        "WindowsSdkDir",
        "ProgramFiles(x86)",
        "PATH",
    ] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    let strict = env::var_os("ISLET_REQUIRE_PRECOMPILED_SHADERS").is_some();
    let reason = if env::var_os("ISLET_RUNTIME_SHADERS").is_some() {
        "ISLET_RUNTIME_SHADERS is set"
    } else if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        "target is not Windows"
    } else if let Some(fxc) = compiler() {
        println!("cargo:rerun-if-changed={}", fxc.display());
        println!("Islet: compiling HLSL with {}", fxc.display());
        return Some(fxc);
    } else {
        "fxc.exe not found (set ISLET_FXC to its path)"
    };
    assert!(!strict, "Islet: precompiled shaders required, but {reason}");
    println!("cargo:warning=Islet: skipping HLSL precompilation, {reason}");
    None
}

/// 生成材质字节码。没有 SDK 时使用空文件标记源码模式，编译器报错则终止构建。
fn build(name: &str, file: &Path, entry: &str, profile: &str) {
    assert!(
        !name.is_empty()
            && name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    );
    println!("cargo:rerun-if-changed={}", file.display());
    static FXC: OnceLock<Option<PathBuf>> = OnceLock::new();
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let blob = out.join(format!("{name}.cso"));
    let Some(fxc) = FXC.get_or_init(select_compiler) else {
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
    // 清空上次产物，防止编译器没有写入新文件时打包旧字节码。
    fs::write(&blob, []).unwrap();
    let result = Command::new(fxc)
        .args(["/nologo", "/T", profile, "/E", entry, "/Ges", "/O3", "/Fo"])
        .arg(&blob)
        .arg(&combined)
        .output()
        .unwrap_or_else(|e| panic!("Cannot start {}: {e}", fxc.display()));
    if !result.status.success() {
        panic!(
            "HLSL error in {}\n{}\n{}",
            file.display(),
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
    }
    // DXBC 头中偏移 24 的小端整数是容器总长度，驱动仍负责校验程序本身。
    let bytes = fs::read(&blob).unwrap();
    assert!(
        bytes.len() >= 32
            && bytes.starts_with(b"DXBC")
            && bytes[24..28] == (bytes.len() as u32).to_le_bytes(),
        "Invalid DXBC output for {} from {}",
        file.display(),
        fxc.display()
    );
    println!(
        "Islet: {} -> {name}.cso ({} bytes)",
        file.display(),
        bytes.len()
    );
}
