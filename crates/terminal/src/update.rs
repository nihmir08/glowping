//! `glowping --update`: the program is a single file, so it fetches the new one and takes its place.
//!
//! Every download has to carry the signature that belongs to the key in `tauri.conf.json`, as with all other versions of
//! Glowping. Fetching is left to curl or wget: one of them is on every server, and the program stays small.

use std::{
    fs,
    io::{self, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use base64::{prelude::BASE64_STANDARD, Engine};
use minisign_verify::{PublicKey, Signature};
use serde_json::Value;

/// The same key and address as in the version with a window.
const CONFIG: &str = include_str!("../../../src-tauri/tauri.conf.json");
const ENTRY: &str = "linux-x86_64-terminal";
/// Another address, for tests. Only what is signed with our key gets through anyway.
const ELSEWHERE: &str = "GLOWPING_RELEASE";

struct Release {
    version: String,
    notes: String,
    url: String,
    signature: String,
}

/// Returns the exit code.
pub fn run() -> i32 {
    match update() {
        Ok(said) => {
            println!("{said}");
            0
        }
        Err(wrong) => {
            eprintln!("{wrong}");
            1
        }
    }
}

fn update() -> Result<String, String> {
    let config: Value = serde_json::from_str(CONFIG).map_err(|error| error.to_string())?;
    let updater = &config["plugins"]["updater"];
    let address = std::env::var(ELSEWHERE)
        .ok()
        .or_else(|| updater["endpoints"][0].as_str().map(Into::into))
        .unwrap_or_default();
    let release = understand(&fetch(&address)?)?;
    let current = env!("CARGO_PKG_VERSION");
    if order(&release.version) <= order(current) {
        return Ok(format!("Glowping {current} is the newest version."));
    }
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    println!("Glowping {} is here, you have {current}.\n\n{}\n", release.version, release.notes);
    let fresh = fetch(&release.url)?;
    verify(&fresh, &release, updater["pubkey"].as_str().unwrap_or_default())?;
    replace(&program, &fresh).map_err(|error| refused(&error, &program))?;
    Ok(format!("Installed: {}", program.display()))
}

fn refused(error: &io::Error, program: &Path) -> String {
    if error.kind() == io::ErrorKind::PermissionDenied {
        let folder = program.parent().unwrap_or(program).display();
        return format!("Only root may change {folder}. Try: sudo {} --update", program.display());
    }
    error.to_string()
}

fn fetch(address: &str) -> Result<Vec<u8>, String> {
    let tools: [(&str, &[&str]); 2] = [("curl", &["-fsSL", "--connect-timeout", "15"]), ("wget", &["-q", "-T", "15", "-O", "-"])];
    for (tool, options) in tools {
        match Command::new(tool).args(options).arg(address).stdin(Stdio::null()).stderr(Stdio::null()).output() {
            Ok(output) if output.status.success() => return Ok(output.stdout),
            Ok(_) => return Err(format!("{address} cannot be reached.")),
            Err(_) => {}
        }
    }
    Err("This needs curl or wget.".into())
}

fn understand(answer: &[u8]) -> Result<Release, String> {
    let all: Value = serde_json::from_slice(answer).map_err(|_| "The description of the newest version is not readable.")?;
    let text = |value: &Value| value.as_str().map(String::from);
    let entry = &all["platforms"][ENTRY];
    let release = || {
        Some(Release {
            version: text(&all["version"])?,
            notes: text(&all["notes"]).unwrap_or_default(),
            url: text(&entry["url"])?,
            signature: text(&entry["signature"])?,
        })
    };
    release().ok_or_else(|| "The newest version does not exist for terminals.".into())
}

fn order(version: &str) -> Vec<u32> {
    version.split(['.', '-', '+']).map_while(|part| part.parse().ok()).collect()
}

/// Key and signature are files of minisign, packed into one line each. The signed comment names the version, so that nobody
/// can pass off an old one as new.
fn verify(data: &[u8], release: &Release, key: &str) -> Result<(), String> {
    let unpack = |packed: &str| BASE64_STANDARD.decode(packed.trim()).ok().and_then(|text| String::from_utf8(text).ok());
    let check = || {
        let key = PublicKey::decode(&unpack(key)?).ok()?;
        let signature = Signature::decode(&unpack(&release.signature)?).ok()?;
        key.verify(data, &signature, true).ok()?;
        let version = signature.trusted_comment().split('\t').find_map(|field| field.strip_prefix("version:"))?;
        (order(version) == order(&release.version)).then_some(())
    };
    check().ok_or_else(|| "The signature is wrong, so nothing was changed.".into())
}

/// A running program cannot be overwritten, but another file can take its name.
fn replace(program: &Path, data: &[u8]) -> io::Result<()> {
    let fresh = PathBuf::from(format!("{}.new", program.display()));
    let mode = fs::metadata(program)?.permissions().mode();
    let written = fs::File::create(&fresh).and_then(|mut file| {
        file.write_all(data)?;
        file.set_permissions(fs::Permissions::from_mode(mode))?;
        file.sync_all()
    });
    let done = written.and_then(|()| fs::rename(&fresh, program));
    if done.is_err() {
        let _ = fs::remove_file(fresh);
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_is_newer() {
        assert!(order("1.10.0") > order("1.9.9") && order("2.0.0") > order("1.99.99"));
        assert!(order("1.1.0") <= order("1.1.0"));
    }

    #[test]
    fn refuses_what_is_not_signed() {
        let config: Value = serde_json::from_str(CONFIG).unwrap();
        let key = config["plugins"]["updater"]["pubkey"].as_str().unwrap();
        let release = understand(br#"{"version":"9.9.9","platforms":{"linux-x86_64-terminal":{"url":"https://example.org","signature":"bm8="}}}"#).unwrap();
        assert!(verify(b"something", &release, key).is_err());
        assert!(understand(b"{}").is_err() && understand(b"<html>").is_err());
    }

    #[test]
    fn takes_the_place_of_the_old_one() {
        let program = std::env::temp_dir().join(format!("glowping-replace-{}", std::process::id()));
        fs::write(&program, "old").unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        replace(&program, b"new").unwrap();
        let mode = fs::metadata(&program).unwrap().permissions().mode() & 0o777;
        assert_eq!((fs::read_to_string(&program).unwrap().as_str(), mode), ("new", 0o755));
        fs::remove_file(program).unwrap();
    }
}
