//! Stages the pinned Microsoft console host and its corresponding DLL.

use std::fs;
use std::io::{Cursor, Read as _};
use std::path::Path;

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{Result, invalid};

pub(crate) fn stage(package: &Path, payload: &Path, triple: &str) -> Result<()> {
    let architecture = match triple.split('-').next() {
        Some("aarch64") => "arm64",
        Some("x86_64") => "x64",
        _ => return Err(invalid("The bundled console host requires x64 or ARM64").into()),
    };
    let manifest: Value =
        serde_json::from_str(include_str!("../../crates/pty/conpty-package.json"))?;
    let package_bytes = byte_count(&manifest, "package_bytes")?;
    let archive_data = read_verified(package, package_bytes, &manifest["package_sha256"])?;
    let mut archive = zip::ZipArchive::new(Cursor::new(archive_data))?;
    let destination = payload.join("conpty");
    fs::create_dir(&destination)?;
    for (field, name) in [("dll", "conpty.dll"), ("host", "OpenConsole.exe")] {
        let expected = &manifest[architecture][field];
        let entry = expected["path"]
            .as_str()
            .ok_or_else(|| invalid("Missing console package entry"))?;
        let file = archive.by_name(entry)?;
        let count = byte_count(expected, "bytes")?;
        let mut contents = Vec::new();
        file.take(count + 1).read_to_end(&mut contents)?;
        verify(&contents, count, &expected["sha256"])?;
        fs::write(destination.join(name), contents)?;
    }
    let notices = payload.join("licenses/microsoft-conpty");
    fs::create_dir_all(&notices)?;
    fs::write(
        notices.join("LICENSE.txt"),
        include_bytes!("../windows/conpty-LICENSE.txt"),
    )?;
    fs::write(
        notices.join("NOTICE.md"),
        include_bytes!("../windows/conpty-NOTICE.md"),
    )?;
    Ok(())
}

fn read_verified(path: &Path, count: u64, hash: &Value) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    fs::File::open(path)?
        .take(count + 1)
        .read_to_end(&mut data)?;
    verify(&data, count, hash)?;
    Ok(data)
}

fn byte_count(value: &Value, key: &str) -> Result<u64> {
    value[key]
        .as_u64()
        .ok_or_else(|| invalid("Missing pinned console package size").into())
}

fn verify(data: &[u8], count: u64, expected_hash: &Value) -> Result<()> {
    if data.len() as u64 != count
        || expected_hash.as_str() != Some(format!("{:x}", Sha256::digest(data)).as_str())
    {
        return Err(
            invalid("The Windows console package does not match the pinned release").into(),
        );
    }
    Ok(())
}
