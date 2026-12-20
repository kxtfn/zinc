//! Installer-managed Equalizer APO profile. Only the marked block belongs to Zinc.
use crate::{Settings, eq::Profile};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

const MARK: &str = "# Zinc managed EQ v1";
const BLOCK: &str = "\r\n# Zinc begin\r\nDevice: all\r\nInclude: Zinc-EQ.txt\r\n# Zinc end\r\n";
const STOCK: &str = "Preamp: -6 dB\nInclude: example.txt\nGraphicEQ: 25 0; 40 0; 63 0; 100 0; 160 0; 250 0; 400 0; 630 0; 1000 0; 1600 0; 2500 0; 4000 0; 6300 0; 10000 0; 16000 0";

fn invalid() -> io::Error {
    io::Error::other("Conflicting or unsupported Equalizer APO configuration")
}
fn replace(path: &Path, data: &[u8]) -> io::Result<()> {
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&temp)?;
    let result = (|| {
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
fn owned(path: &Path) -> io::Result<bool> {
    match fs::read(path) {
        Ok(bytes) if bytes.starts_with(format!("{MARK}\r\n").as_bytes()) => Ok(true),
        Ok(_) => Err(invalid()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}
fn render(output: &str, profile: &Profile) -> io::Result<String> {
    let mut data = format!("{MARK}\r\n");
    if output.is_empty() {
        return Ok(data);
    }
    let guid = output
        .rsplit_once('{')
        .and_then(|(_, tail)| tail.strip_suffix('}'))
        .ok_or_else(invalid)?;
    if !output.starts_with("{0.0.0.")
        || guid.len() != 36
        || !guid.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
    {
        return Err(invalid());
    }
    data.push_str(&format!(
        "Device: {guid}\r\nChannel: all\r\n{}Device: all\r\n",
        profile.filters()
    ));
    Ok(data)
}
pub fn sync(root: &Path, output: &str, p: &Profile) -> io::Result<()> {
    let file = root.join("Zinc-EQ.txt");
    if !owned(&file)? {
        return Err(invalid());
    }
    replace(&file, render(output, p)?.as_bytes())
}
fn link(root: &Path, output: &str, p: &Profile, fresh: bool) -> io::Result<()> {
    if !root.is_absolute() {
        return Err(invalid());
    }
    let cfg = root.join("config.txt");
    let original = fs::read(&cfg)?;
    if original.contains(&0) {
        return Err(invalid());
    }
    let text = String::from_utf8_lossy(&original);
    let managed = text.contains(BLOCK);
    if !managed
        && (text.contains("# Zinc begin")
            || text.lines().any(|line| {
                let line = line.trim_start().to_ascii_lowercase();
                line.starts_with("include:") && line.contains("zinc-eq.txt")
            }))
    {
        return Err(invalid());
    }
    let file = root.join("Zinc-EQ.txt");
    let exists = owned(&file)?;
    let profile = render(output, p)?;
    if !managed {
        let backup = root.join("config.txt.zinc.bak");
        if !backup.exists() {
            fs::File::create_new(&backup)?.write_all(&original)?;
        }
        let stock = fresh && text.replace("\r\n", "\n").trim() == STOCK;
        let mut next = if stock { Vec::new() } else { original.clone() };
        next.extend_from_slice(BLOCK.as_bytes());
        if !exists {
            fs::File::create_new(&file)?.write_all(profile.as_bytes())?;
        }
        if fs::read(&cfg)? != original {
            return Err(invalid());
        }
        replace(&cfg, &next)?;
    }
    if exists {
        replace(&file, profile.as_bytes())?;
    } else if managed {
        fs::File::create_new(&file)?.write_all(profile.as_bytes())?;
    }
    Ok(())
}
fn unlink(root: &Path) -> io::Result<()> {
    let cfg = root.join("config.txt");
    let data = fs::read(&cfg)?;
    let Some(pos) = data
        .windows(BLOCK.len())
        .position(|v| v == BLOCK.as_bytes())
    else {
        return Ok(());
    };
    let mut next = data.clone();
    next.drain(pos..pos + BLOCK.len());
    if pos == 0 {
        let backup = fs::read(root.join("config.txt.zinc.bak"))?;
        if String::from_utf8_lossy(&backup)
            .replace("\r\n", "\n")
            .trim()
            == STOCK
        {
            next = [backup, b"\r\n".to_vec(), next].concat();
        }
    }
    if fs::read(&cfg)? != data {
        return Err(invalid());
    }
    replace(&cfg, &next)?;
    let file = root.join("Zinc-EQ.txt");
    if owned(&file)? {
        fs::remove_file(file)?;
    }
    Ok(())
}
pub fn configure(action: &str) -> io::Result<()> {
    let path = crate::dir().join("settings.json");
    let mut settings = if path.exists() {
        serde_json::from_slice::<Settings>(&fs::read(path)?)?
    } else {
        Settings::load()
    };
    if action == "--unlink-apo" {
        if let Some(root) = settings.apo_dir.take() {
            if root.join("config.txt").exists() {
                unlink(&root)?;
            }
            settings.auto_eq = false;
            settings.save()?;
        }
        return Ok(());
    }
    let root = PathBuf::from(std::env::args_os().nth(2).ok_or_else(invalid)?);
    let output = crate::audio::default_output().unwrap_or_default();
    let profile = settings.profiles.get(&output).cloned().unwrap_or_default();
    link(&root, &output, &profile, action == "--link-new-apo")?;
    settings.auto_eq = true;
    settings.apo_dir = Some(root);
    settings.save()
}

#[cfg(test)]
mod tests {
    use super::*;
    const DEVICE: &str = "{0.0.0.00000000}.{12345678-1111-2222-3333-444444444444}";
    #[test]
    fn managed_profile_roundtrip() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!(
            "zinc-apo-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root)?;
        let cfg = root.join("config.txt");
        let file = root.join("Zinc-EQ.txt");
        let custom = b"# custom\r\nPreamp: -2 dB\r\n";
        fs::write(&cfg, custom)?;
        for _ in 0..2 {
            link(&root, DEVICE, &Profile::named(1), false)?;
        }
        assert_eq!(
            fs::read(&cfg)?,
            [custom.as_slice(), BLOCK.as_bytes()].concat()
        );
        assert_eq!(fs::read(root.join("config.txt.zinc.bak"))?, custom);
        assert!(fs::read_to_string(&file)?.contains("Device: 12345678-"));
        sync(&root, DEVICE, &Profile::named(3))?;
        assert!(fs::read_to_string(&file)?.contains("Gain -3.0 dB"));
        fs::OpenOptions::new()
            .append(true)
            .open(&cfg)?
            .write_all(b"# later")?;
        unlink(&root)?;
        assert_eq!(fs::read(&cfg)?, [custom.as_slice(), b"# later"].concat());
        fs::write(&file, b"third party")?;
        assert!(link(&root, DEVICE, &Profile::default(), false).is_err());
        assert_eq!(fs::read(&file)?, b"third party");
        fs::remove_file(file)?;
        fs::remove_file(root.join("config.txt.zinc.bak"))?;
        fs::write(&cfg, STOCK)?;
        link(&root, DEVICE, &Profile::default(), true)?;
        assert_eq!(fs::read_to_string(&cfg)?, BLOCK);
        unlink(&root)?;
        assert_eq!(fs::read_to_string(&cfg)?.trim(), STOCK);
        fs::remove_file(cfg)?;
        fs::remove_file(root.join("config.txt.zinc.bak"))?;
        fs::remove_dir(root)
    }
    #[test]
    fn reject_capture_and_malformed_ids() {
        for id in [
            "{0.0.1.00000000}.{12345678-1111-2222-3333-444444444444}",
            "{0.0.0.0}.{bad\nInclude: x}",
        ] {
            assert!(render(id, &Profile::default()).is_err());
        }
        assert!(!render("", &Profile::default()).unwrap().contains("Filter"));
    }
}
