//! Programı ~/.limit-akis/bin'e kopyalar ve limit hook'unu bu Mac'teki bütün Claude Code ayarlarına ekler.

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Map, Value, json};

use crate::flow::Flow;
use crate::store::{self, home, root};

const MARK: &str = "limit-akis-hook";
const WANTED: &str = "hook-acik";

pub fn with_hook(settings: &Value, command: Option<&str>) -> Value {
    let mut s = settings.clone();
    let ours = |g: &Value| g["hooks"].as_array().is_some_and(|h| h.iter().any(|h| h["command"].as_str().is_some_and(|c| c.contains(MARK))));
    let mut groups = s["hooks"]["StopFailure"].as_array().cloned().unwrap_or_default();
    groups.retain(|g| !ours(g));
    if let Some(command) = command {
        groups.push(json!({"matcher": "rate_limit", "hooks": [{"type": "command", "command": command, "timeout": 10}]}));
    }
    let Some(top) = s.as_object_mut() else { return settings.clone() };
    if let Some(hooks) = top.entry("hooks").or_insert_with(|| Map::new().into()).as_object_mut() {
        if groups.is_empty() { hooks.shift_remove("StopFailure"); } else { hooks.insert("StopFailure".into(), groups.into()); }
    }
    s
}

/// ~/.claude, etkin CLAUDE_CONFIG_DIR ve Orca'nın hesap profilleri: her birinin limiti ayrı dolar.
fn settings_files() -> BTreeSet<PathBuf> {
    let mut dirs = vec![home().join(".claude")];
    dirs.extend(std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from));
    let orca = fs::read_dir(home().join("Library/Application Support/orca/claude-profiles"));
    dirs.extend(orca.into_iter().flatten().flatten().map(|d| d.path().join("home")));
    dirs.iter().filter_map(|d| fs::canonicalize(d.join("settings.json")).ok()).collect()
}

/// Zamanlı akış varken dakikada bir bakan LaunchAgent; yoksa kaldırılır.
pub fn clock(on: bool) -> Result<(), Box<dyn Error>> {
    // Başka veri klasörü (test) ayrı zamanlayıcıdır.
    let other = std::env::var_os("LIMIT_AKIS_DIR").and_then(|_| Some(format!(".{}", root().file_name()?.display())));
    let label = format!("dev.limit-akis.saat{}", other.unwrap_or_default());
    let file = home().join("Library/LaunchAgents").join(format!("{label}.plist"));
    let bin = Some(root().join("bin/limit-akis")).filter(|b| b.exists()).map_or_else(std::env::current_exe, Ok)?;
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;");
    let env: String = ["LIMIT_AKIS_DIR", "LIMIT_AKIS_QUIET", "LIMIT_AKIS_SOCKET"].iter()
        .filter_map(|k| Some(format!("<key>{k}</key><string>{}</string>", esc(&std::env::var(k).ok()?)))).collect();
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

/// MCP sunucusunu Claude Code'a kendi komutuyla kaydeder; her hesap profilinin kaydı ayrıdır.
fn register(on: bool, bin: &Path) {
    let default = fs::canonicalize(home().join(".claude")).ok();
    for dir in settings_files().iter().filter_map(|f| f.parent()) {
        let claude = |args: &[&str]| {
            let mut c = Command::new("claude");
            c.args(args).current_dir(home()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            // Varsayılan profilde değişken verilmez: kaydı ~/.claude.json'dadır.
            if Some(dir) == default.as_deref() { c.env_remove("CLAUDE_CONFIG_DIR") } else { c.env("CLAUDE_CONFIG_DIR", dir) };
            c.status().is_ok_and(|s| s.success())
        };
        claude(&["mcp", "remove", "-s", "user", "limit-akis"]);
        if on {
            let ok = claude(&["mcp", "add", "-s", "user", "limit-akis", "--", &bin.display().to_string(), "mcp"]);
            println!("MCP {}: {}", if ok { "eklendi" } else { "EKLENEMEDİ" }, dir.display());
        }
    }
}

fn command(bin: &Path) -> String {
    format!("'{}' tetik # {MARK}", bin.display().to_string().replace('\'', r"'\''"))
}

fn replace(f: &Path, before: &str, after: &Value) -> io::Result<()> {
    let beside = |end: &str| PathBuf::from(format!("{}.{end}", f.display()));
    // Yeniden kurulum, hook'suz ilk yedeği ezmesin.
    if !before.contains(MARK) {
        fs::copy(f, beside("limit-akis-yedek"))?;
    }
    let tmp = beside(&format!("limit-akis-tmp-{}", std::process::id()));
    fs::write(&tmp, serde_json::to_string_pretty(after)? + "\n")?;
    fs::set_permissions(&tmp, fs::metadata(f)?.permissions())?;
    // O arada başkası yazdıysa onunkini ezme.
    if fs::read_to_string(f)? != before {
        return fs::remove_file(&tmp);
    }
    fs::rename(&tmp, f)
}

/// Oturum boyunca dakikada bir bakar. Hook'u ısrarla silen bir programla sonsuza dek çekişmez.
pub fn keep_healed() {
    let mut fixed = heal().unwrap_or(false) as u32;
    std::thread::spawn(move || while fixed < 20 {
        std::thread::sleep(std::time::Duration::from_secs(60));
        fixed += heal().unwrap_or(false) as u32;
    });
}

/// MCP açılırken ve açık kaldıkça: başka bir program bu oturumun ayar dosyasından hook'u silmişse geri ekler.
fn heal() -> Result<bool, Box<dyn Error>> {
    let dir = std::env::var_os("CLAUDE_CONFIG_DIR").map_or_else(|| home().join(".claude"), PathBuf::from);
    let bin = root().join("bin/limit-akis");
    if !root().join(WANTED).exists() || !bin.exists() {
        return Ok(false);
    }
    let f = fs::canonicalize(dir.join("settings.json"))?;
    let before = fs::read_to_string(&f)?;
    if before.contains(MARK) {
        return Ok(false);
    }
    replace(&f, &before, &with_hook(&serde_json::from_str(&before)?, Some(&command(&bin))))?;
    // Kimin sildiği araştırılabilsin.
    let mut log = fs::OpenOptions::new().create(true).append(true).open(root().join("onarim.log"))?;
    writeln!(log, "{} {}", store::now(), f.display())?;
    Ok(true)
}

pub fn install(on: bool) -> Result<(), Box<dyn Error>> {
    let bin = root().join("bin/limit-akis");
    if on {
        fs::create_dir_all(root().join("bin"))?;
        // Çalışan programın üzerine yazmak macOS'ta onu öldürür: yanına kopyalayıp yerine taşı.
        let new = bin.with_extension("yeni");
        fs::copy(std::env::current_exe()?, &new)?;
        fs::rename(&new, &bin)?;
    }
    let command = command(&bin);
    // Yalnız kurulu programda durur: kaldırılan hook kendiliğinden geri gelmesin.
    if on { fs::write(root().join(WANTED), "")? } else { let _ = fs::remove_file(root().join(WANTED)); }
    for f in settings_files() {
        let before = fs::read_to_string(&f)?;
        let settings: Value = serde_json::from_str(&before).map_err(|e| format!("{}: {e}", f.display()))?;
        let after = with_hook(&settings, on.then_some(&command));
        if after == settings {
            println!("Değişmedi: {}", f.display());
            continue;
        }
        replace(&f, &before, &after)?;
        println!("{}: {}", if on { "Hook eklendi" } else { "Hook kaldırıldı" }, f.display());
    }
    register(on, &bin);
    clock(on && store::flows()?.iter().any(Flow::scheduled))?;
    if on {
        println!("Panel: {} panel", bin.display());
    }
    Ok(())
}
