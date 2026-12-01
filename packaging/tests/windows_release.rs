use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const X64: u16 = 0x8664;
const ARM64: u16 = 0xaa64;
const EXECUTABLE: u16 = 0x0002;
const DLL: u16 = 0x2000;

#[test]
fn windows_release_requires_the_matching_worker_and_archives_it_with_the_app() {
    let fixture = Fixture::new();
    let binaries = fixture.0.join("binaries");
    let output = fixture.0.join("output");
    fs::create_dir(&binaries).unwrap();
    let programs = [
        ("kortty.exe", executable(ARM64, EXECUTABLE, b"desktop")),
        ("kortty-cli.exe", executable(ARM64, EXECUTABLE, b"control")),
        (
            "kortty-ssh-worker.exe",
            executable(ARM64, EXECUTABLE, b"confined worker"),
        ),
    ];
    for (name, contents) in &programs[..2] {
        fs::write(binaries.join(name), contents).unwrap();
    }
    let (worker_name, worker) = &programs[2];
    let worker_path = binaries.join(worker_name);

    let check_rejected = || {
        let result = package(&binaries, &output);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains(worker_name));
        assert!(!output.exists(), "validation must precede publication");
    };
    check_rejected();
    fs::write(&worker_path, executable(X64, EXECUTABLE, b"wrong machine")).unwrap();
    check_rejected();
    fs::write(&worker_path, executable(ARM64, EXECUTABLE | DLL, b"DLL")).unwrap();
    check_rejected();
    fs::write(&worker_path, worker).unwrap();

    let result = package(&binaries, &output);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let path = PathBuf::from(String::from_utf8(result.stdout).unwrap().trim());
    assert_eq!(
        path.extension().and_then(|value| value.to_str()),
        Some("zip")
    );
    let stem = path.file_stem().unwrap().to_str().unwrap();
    let mut archive = zip::ZipArchive::new(File::open(&path).unwrap()).unwrap();
    for (name, expected) in &programs {
        let mut file = archive.by_name(&format!("{stem}/{name}")).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        assert_eq!(&bytes, expected);
        assert_eq!(file.unix_mode().unwrap() & 0o777, 0o755);
    }
    let executables = archive
        .file_names()
        .map(|name| name.unwrap())
        .filter(|name| name.ends_with(".exe"))
        .count();
    assert_eq!(executables, programs.len());
    assert!(path.with_extension("zip.sha256").is_file());

    let notices = Path::new(env!("CARGO_MANIFEST_DIR")).join("../third-party/latex-rust");
    for name in [
        "license-stix-ofl.txt",
        "license-lppl-1.3c.txt",
        "notice.txt",
        "dvipsnames.tsv",
    ] {
        assert!(
            archive
                .by_name(&format!("{stem}/licenses/latex-rust/{name}"))
                .is_ok()
        );
    }
    let mut colors = archive
        .by_name(&format!("{stem}/licenses/latex-rust/dvipsnames.tsv"))
        .unwrap();
    let mut data = Vec::new();
    colors.read_to_end(&mut data).unwrap();
    assert_eq!(data, fs::read(notices.join("dvipsnames.tsv")).unwrap());
    drop(colors);

    let accesskit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/accesskit-windows");
    for (source, bundled) in [
        ("LICENSE-APACHE", "license-apache.txt"),
        ("LICENSE-MIT", "license-mit.txt"),
        ("LICENSE.chromium", "license.chromium"),
    ] {
        let mut notice = archive
            .by_name(&format!("{stem}/licenses/accesskit-windows/{bundled}"))
            .unwrap();
        let mut bytes = Vec::new();
        notice.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, fs::read(accesskit.join(source)).unwrap());
    }
}

fn package(binaries: &Path, output: &Path) -> Output {
    package_command("aarch64-pc-windows-msvc", binaries, output)
        .output()
        .unwrap()
}

#[cfg(windows)]
#[test]
#[ignore = "requires Windows with WiX Toolset 4 or later and its matching UI extension"]
fn native_windows_msi_preserves_the_zip_and_accepts_long_staging_paths() {
    use sha2::{Digest, Sha256};

    let fixture = Fixture::new();
    let binaries = fixture.0.join("native programs");
    fs::create_dir(&binaries).unwrap();
    let executable = std::env::current_exe().unwrap();
    for name in ["kortty.exe", "kortty-cli.exe", "kortty-ssh-worker.exe"] {
        fs::copy(&executable, binaries.join(name)).unwrap();
    }
    let triple = if cfg!(target_arch = "aarch64") {
        "aarch64-pc-windows-msvc"
    } else {
        "x86_64-pc-windows-msvc"
    };
    let output = fixture
        .0
        .join("long output directory ".repeat(7).trim_end())
        .join("a second level to exceed the legacy Windows path limit");
    let temporary = fixture
        .0
        .join("long temporary directory ".repeat(7).trim_end())
        .join("a second level to exceed the legacy Windows path limit");
    fs::create_dir_all(&temporary).unwrap();
    let result = package_command(triple, &binaries, &output)
        .env("TEMP", &temporary)
        .env("TMP", &temporary)
        .arg("--windows-msi")
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let zip = PathBuf::from(String::from_utf8(result.stdout).unwrap().trim());
    assert!(zip.is_file());
    assert!(zip.with_extension("zip.sha256").is_file());
    let msi = zip.with_extension("msi");
    let bytes = fs::read(&msi).unwrap();
    assert!(bytes.starts_with(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]));
    assert_eq!(
        fs::read_to_string(msi.with_extension("msi.sha256")).unwrap(),
        format!(
            "{:x}  {}\n",
            Sha256::digest(bytes),
            msi.file_name().unwrap().to_str().unwrap()
        )
    );
}

fn package_command(triple: &str, binaries: &Path, output: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kortty-package"));
    command
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap())
        .args(["--target", triple, "--bin-dir"])
        .arg(binaries)
        .arg("--output-dir")
        .arg(output);
    command
}

fn executable(machine: u16, characteristics: u16, payload: &[u8]) -> Vec<u8> {
    // Test doubles for native artifacts. Only the DOS, COFF and PE32+ header
    // fields used by the packager are needed. These files are never executed.
    let mut bytes = vec![0; 90];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[60..64].copy_from_slice(&64_u32.to_le_bytes());
    bytes[64..68].copy_from_slice(b"PE\0\0");
    bytes[68..70].copy_from_slice(&machine.to_le_bytes());
    bytes[86..88].copy_from_slice(&characteristics.to_le_bytes());
    bytes[88..90].copy_from_slice(&0x20b_u16.to_le_bytes());
    bytes.extend_from_slice(payload);
    bytes
}

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).unwrap();
        let root = std::env::temp_dir().join(format!(
            "kortty-windows-package-{:032x}",
            u128::from_le_bytes(nonce)
        ));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
