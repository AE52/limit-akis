//! Programı ~/.limit-akis/bin'e kopyalar ve limit hook'unu bu bilgisayardaki bütün Claude Code ayarlarına ekler.

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Map, Value, json};

use crate::flow::Flow;
use crate::host;
use crate::os::{self, home};
use crate::store::{self, root};

pub const MARK: &str = "limit-akis-hook";
const WANTED: &str = "hook-acik";

pub fn with_hook(settings: &Value, command: Option<&str>) -> Value {
    let mut s = settings.clone();
    let ours = |g: &Value| g["hooks"].as_array().is_some_and(|h| h.iter().any(|h| h["command"].as_str().is_some_and(|c| c.contains(MARK)) || h["args"].as_array().is_some_and(|a| a.iter().any(|a| a == MARK))));
    let mut groups = s["hooks"]["StopFailure"].as_array().cloned().unwrap_or_default();
    groups.retain(|g| !ours(g));
    if let Some(command) = command {
        let mut hook = json!({"type": "command", "command": command, "timeout": 10});
        if let Some(args) = os::hook_args(MARK) { hook["args"] = args.into() }
        groups.push(json!({"matcher": "rate_limit", "hooks": [hook]}));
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
    let orca = fs::read_dir(os::orca());
    dirs.extend(orca.into_iter().flatten().flatten().map(|d| d.path().join("home")));
    dirs.iter().filter_map(|d| os::canonical(&d.join("settings.json")).ok()).collect()
}

/// Zamanlı akış varken dakikada bir bakan zamanlayıcı; yoksa kaldırılır.
pub fn clock(on: bool) -> Result<(), Box<dyn Error>> {
    // Başka veri klasörü (test) ayrı zamanlayıcıdır.
    let other = std::env::var_os("LIMIT_AKIS_DIR").and_then(|_| Some(format!(".{}", root().file_name()?.display())));
    let label = format!("dev.limit-akis.saat{}", other.unwrap_or_default());
    let bin = Some(installed()).filter(|b| b.exists()).map_or_else(std::env::current_exe, Ok)?;
    os::clock(&label, &bin, on)
}

/// MCP sunucusunu Claude Code'a kendi komutuyla kaydeder; her hesap profilinin kaydı ayrıdır.
fn register(on: bool, bin: &Path) {
    let default = os::canonical(&home().join(".claude")).ok();
    for dir in settings_files().iter().filter_map(|f| f.parent()) {
        let claude = |args: &[&str]| os::CLAUDE.iter().find_map(|name| {
            let mut c = Command::new(name);
            c.args(args).current_dir(home()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            // Varsayılan profilde değişken verilmez: kaydı ~/.claude.json'dadır.
            if Some(dir) == default.as_deref() { c.env_remove("CLAUDE_CONFIG_DIR") } else { c.env("CLAUDE_CONFIG_DIR", dir) };
            c.status().ok()
        }).is_some_and(|s| s.success());
        claude(&["mcp", "remove", "-s", "user", "limit-akis"]);
        if on {
            let ok = claude(&["mcp", "add", "-s", "user", "limit-akis", "--", &bin.display().to_string(), "mcp"]);
            println!("MCP {}: {}", if ok { "eklendi" } else { "EKLENEMEDİ" }, dir.display());
        }
    }
}

/// Paneldeki "Chrome'a bağla": `kur` çalıştırılmamışsa da eklenti ve Chrome kaydı hazır olsun.
pub fn extension() -> Result<PathBuf, Box<dyn Error>> {
    // Başka veri klasörüyle (test) açılan panel, kullanıcının Chrome kaydını değiştirmesin.
    if std::env::var_os("LIMIT_AKIS_DIR").is_some() {
        return Ok(host::extension());
    }
    let bin = Some(installed()).filter(|b| b.exists()).map_or_else(std::env::current_exe, Ok)?;
    host::install(true, &os::canonical(&bin)?)?;
    Ok(host::extension())
}

fn installed() -> PathBuf {
    root().join(format!("bin/limit-akis{}", std::env::consts::EXE_SUFFIX))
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
    os::rename(&tmp, f)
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
    let bin = installed();
    if !root().join(WANTED).exists() || !bin.exists() {
        return Ok(false);
    }
    let f = os::canonical(&dir.join("settings.json"))?;
    let before = fs::read_to_string(&f)?;
    if before.contains(MARK) {
        return Ok(false);
    }
    replace(&f, &before, &with_hook(&serde_json::from_str(&before)?, Some(&os::hook(&bin, MARK))))?;
    // Kimin sildiği araştırılabilsin.
    let mut log = fs::OpenOptions::new().create(true).append(true).open(root().join("onarim.log"))?;
    writeln!(log, "{} {}", store::now(), f.display())?;
    Ok(true)
}

pub fn install(on: bool) -> Result<(), Box<dyn Error>> {
    let bin = installed();
    if on {
        fs::create_dir_all(root().join("bin"))?;
        // Çalışan programın üzerine yazmak macOS'ta onu öldürür: yanına kopyalayıp yerine taşı.
        let new = bin.with_extension("yeni");
        fs::copy(std::env::current_exe()?, &new)?;
        os::swap(&new, &bin)?;
    }
    host::install(on, &bin)?;
    let command = os::hook(&bin, MARK);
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
        println!("Chrome eklentisi: {}", host::extension().display());
        println!("İlk kurulumda bir kez: Chrome'da chrome://extensions aç, Geliştirici modu'nu aç, bu klasörü sayfaya sürükle. Panel de gösterir.");
    }
    Ok(())
}
