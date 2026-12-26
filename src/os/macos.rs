use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::{home, native_host_in};

fn osa(script: &str, arg: &str) -> String {
    let out = Command::new("/usr/bin/osascript").args(["-e", script, arg]).stderr(Stdio::null()).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

pub fn notify(text: &str) {
    osa("on run a\ndisplay notification (item 1 of a) with title \"Limit Akış\"\nend run", text);
}

/// Pencere gösterilemezse ya da 10 dakika yanıtlanmazsa onay yoktur.
pub fn approve(text: &str) -> bool {
    osa("on run a\nactivate\nset r to display dialog (item 1 of a) with title \"Limit Akış\" buttons {\"Vazgeç\", \"Devam\"} default button \"Devam\" giving up after 600\nif gave up of r then return \"\"\nreturn button returned of r\nend run", text) == "Devam"
}

/// Bu süreç yaşadıkça boşta uyku olmaz; süreç bitince caffeinate de biter.
pub fn keep_awake() {
    let _ = Command::new("/usr/bin/caffeinate").args(["-i", "-w", &std::process::id().to_string()]).stdout(Stdio::null()).spawn();
}

/// Adresi ya da klasörü varsayılan programda açar.
pub fn open(what: &Path) -> io::Result<()> {
    Command::new("/usr/bin/open").arg(what).status().map(|_| ())
}

pub fn orca() -> PathBuf {
    home().join("Library/Application Support/orca/claude-profiles")
}

/// Dakikada bir bakan LaunchAgent.
pub fn clock(label: &str, bin: &Path, on: bool) -> Result<(), Box<dyn Error>> {
    let file = home().join("Library/LaunchAgents").join(format!("{label}.plist"));
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;");
    let env: String = super::env().map(|(k, v)| format!("<key>{k}</key><string>{}</string>", esc(&v))).collect();
    let plist = format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>{label}</string>
<key>ProgramArguments</key><array><string>{}</string><string>calistir</string><string>--saat</string></array>
<key>EnvironmentVariables</key><dict>{env}</dict>
<key>StartInterval</key><integer>60</integer>
<key>RunAtLoad</key><true/>
</dict></plist>
"#, esc(&bin.display().to_string()));
    let now = fs::read_to_string(&file).ok();
    if now.as_deref() == on.then_some(plist.as_str()) {
        return Ok(());
    }
    // SAFETY: getuid her zaman başarılıdır.
    let domain = format!("gui/{}", unsafe { libc::getuid() });
    let launchctl = |args: &[&str]| Command::new("/bin/launchctl").args(args).stdout(Stdio::null()).stderr(Stdio::null()).status();
    if now.is_some() {
        launchctl(&["bootout", &format!("{domain}/{label}")])?;
        fs::remove_file(&file)?;
    }
    if on {
        fs::create_dir_all(file.parent().ok_or("klasör yok")?)?;
        fs::write(&file, plist)?;
        if !launchctl(&["bootstrap", &domain, &file.display().to_string()])?.success() {
            fs::remove_file(&file)?;
            return Err("launchd zamanlayıcıyı almadı".into());
        }
    }
    Ok(())
}

pub fn native_host(name: &str, text: Option<&str>) -> io::Result<()> {
    native_host_in(&home().join("Library/Application Support"), &["Google/Chrome", "Chromium", "BraveSoftware/Brave-Browser", "Microsoft Edge"], name, text)
}
