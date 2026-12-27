//! Kurulum ve zamanlayıcı, geçici ev klasöründe. Gerçek ayarlara, crontab'a ve systemd'ye dokunmaz.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env::consts::EXE_SUFFIX, fs};

use serde_json::{Value, json};

const BIN: &str = env!("CARGO_BIN_EXE_limit-akis");

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("limit-akis-{name}-{}", std::process::id()));
        for d in ["araclar", ".claude", "kok/data"] {
            fs::create_dir_all(dir.join(d)).unwrap();
        }
        fs::write(dir.join(".claude/settings.json"), r#"{"model":"x"}"#).unwrap();
        Self(dir)
    }
    fn run(&self, bin: &Path, arg: &str) -> Command {
        let mut c = Command::new(bin);
        // Boş PATH: gerçek claude, systemctl ve crontab bulunmasın.
        c.arg(arg).env("HOME", &self.0).env("USERPROFILE", &self.0).env("PATH", self.0.join("araclar")).env("LIMIT_AKIS_DIR", self.0.join("kok"));
        for k in ["CLAUDE_CONFIG_DIR", "APPDATA", "XDG_CONFIG_HOME"] { c.env_remove(k); }
        c
    }
    fn ok(&self, arg: &str) { assert!(self.run(BIN.as_ref(), arg).stdout(Stdio::null()).status().unwrap().success(), "{arg}") }
    fn settings(&self) -> Value { serde_json::from_slice(&fs::read(self.0.join(".claude/settings.json")).unwrap()).unwrap() }
    #[cfg(not(target_os = "macos"))]
    fn timed(&self, every: u64) {
        fs::write(self.0.join("kok/data/flows.json"), json!([{"id": "a", "name": "a", "url": "u", "everyMin": every, "steps": []}]).to_string()).unwrap();
    }
}

impl Drop for Home {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

#[test]
fn install_replaces_a_running_program_and_uninstall_is_clean() {
    let h = Home::new("kur");
    h.ok("kur");
    let bin = h.0.join(format!("kok/bin/limit-akis{EXE_SUFFIX}"));
    let hook = h.settings()["hooks"]["StopFailure"][0]["hooks"][0].take();
    // Ayardaki komut gerçekten çalışır: Windows'ta doğrudan, ötekilerde kabukla başlar.
    let mut c = match hook["args"].as_array() {
        Some(args) => { let mut c = h.run(hook["command"].as_str().unwrap().as_ref(), args[0].as_str().unwrap()); c.arg(args[1].as_str().unwrap()); c }
        None => { let mut c = h.run("/bin/sh".as_ref(), "-c"); c.arg(hook["command"].as_str().unwrap()); c }
    };
    fs::write(h.0.join("girdi"), "{}").unwrap();
    assert!(c.stdin(fs::File::open(h.0.join("girdi")).unwrap()).status().unwrap().success());
    // Açık Claude Code oturumunun MCP sunucusu eski programı kullanırken yeniden kurulum.
    let mut old = h.run(&bin, "mcp").stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
    h.ok("kur");
    assert!(old.try_wait().unwrap().is_none(), "açık oturum sürmeli");
    drop(old.stdin.take());
    old.wait().unwrap();
    assert!(h.run(&bin, "prompt").stdout(Stdio::null()).status().unwrap().success());
    h.ok("kaldir");
    assert_eq!(h.settings()["hooks"], json!({}));
}

#[cfg(unix)]
#[test]
fn data_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let h = Home::new("izin");
    fs::write(h.0.join("kok/data/flows.json"), json!([{"id": "a", "name": "a", "url": "u", "onReset": true, "steps": []}]).to_string()).unwrap();
    fs::write(h.0.join("girdi"), r#"{"error":"rate_limit","last_assistant_message":"resets in 3h"}"#).unwrap();
    assert!(h.run(BIN.as_ref(), "tetik").stdin(fs::File::open(h.0.join("girdi")).unwrap()).status().unwrap().success());
    let mode = |f: &str| fs::metadata(h.0.join(f)).unwrap().permissions().mode() & 0o777;
    assert_eq!([mode("kok"), mode("kok/data/limit.json")], [0o700, 0o600]);
}

/// Sahte systemctl ve crontab ile: önce systemd, o yoksa kullanıcının satırlarına dokunmadan crontab.
#[cfg(target_os = "linux")]
#[test]
fn clock_uses_systemd_or_cron() {
    use std::os::unix::fs::PermissionsExt;
    let h = Home::new("saat");
    let tool = |name: &str, body: &str| {
        let f = h.0.join("araclar").join(name);
        fs::write(&f, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&f, fs::Permissions::from_mode(0o755)).unwrap();
    };
    let table = h.0.join("crontab");
    let units = || fs::read_dir(h.0.join(".config/systemd/user")).map_or(0, |d| d.flatten().count());
    tool("crontab", &format!("f='{}'\n[ \"$1\" = - ] && exec /bin/cat >\"$f\"\n[ -f \"$f\" ] || {{ echo 'no crontab for x' >&2; exit 1; }}\nexec /bin/cat \"$f\"", table.display()));

    tool("systemctl", "exit 1");
    h.timed(5);
    h.ok("kur");
    assert_eq!(fs::read_to_string(&table).unwrap().lines().count(), 1, "boş crontab");
    fs::write(&table, "0 1 * * * yedek\n").unwrap();
    h.ok("kur");
    h.ok("kur");
    let t = fs::read_to_string(&table).unwrap();
    assert!(t.starts_with("0 1 * * * yedek\n* * * * * LIMIT_AKIS_DIR='") && t.contains("bin/limit-akis' calistir --saat >/dev/null") && t.lines().count() == 2 && units() == 0, "{t}");

    tool("systemctl", "exit 0");
    h.ok("kur");
    assert_eq!((fs::read_to_string(&table).unwrap().as_str(), units()), ("0 1 * * * yedek\n", 2), "systemd gelince satır kalkar");
    h.timed(0);
    h.ok("kur");
    assert_eq!(units(), 0);

    // Okunamayan crontab'ın üzerine yazılmaz.
    tool("systemctl", "exit 1");
    tool("crontab", &format!("[ \"$1\" = - ] && exec /bin/cat >'{}'\necho bozuk >&2; exit 1", table.display()));
    h.timed(5);
    assert!(!h.run(BIN.as_ref(), "kur").stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap().success());
    assert_eq!(fs::read_to_string(&table).unwrap(), "0 1 * * * yedek\n");
}

#[cfg(windows)]
#[test]
#[ignore = "gerçek Görev Zamanlayıcı'ya geçici bir görev yazar"]
fn clock_registers_a_scheduled_task() {
    let h = Home::new("saat");
    let name = "dev.limit-akis.saat.kok";
    let there = || Command::new("schtasks").args(["/Query", "/TN", name]).stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap().success();
    h.timed(5);
    h.ok("kur");
    assert!(there(), "görev yok");
    assert!(Command::new("schtasks").args(["/Run", "/TN", name]).status().unwrap().success());
    // Oturumsuz bir makinede görev başlamayabilir; yalnız bilgi verir.
    let ran = (0..75).any(|_| { std::thread::sleep(std::time::Duration::from_secs(1)); h.0.join("kok/data/runs.json").exists() });
    println!("görev akışı başlattı: {ran}");
    h.timed(0);
    h.ok("kur");
    assert!(!there(), "görev kaldı");
}

/// Eklentiyi taklit eder: programı Chrome gibi başlatır, çağrıya cevap verir.
#[test]
fn extension_host_answers_only_callers_with_the_key() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpStream;
    let h = Home::new("kopru");
    let manifest: Value = serde_json::from_str(include_str!("../eklenti/manifest.json")).unwrap();
    assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"), "eklenti yeni sürümü buradan anlar");
    let send = |to: &mut dyn Write, v: Value| { let b = v.to_string(); to.write_all(&(b.len() as u32).to_ne_bytes()).unwrap(); to.write_all(b.as_bytes()).unwrap(); to.flush().unwrap() };
    let get = |from: &mut dyn Read| { let mut n = [0; 4]; from.read_exact(&mut n).unwrap(); let mut b = vec![0; u32::from_ne_bytes(n) as usize]; from.read_exact(&mut b).unwrap(); serde_json::from_slice::<Value>(&b).unwrap() };
    let mut c = h.run(BIN.as_ref(), limit_akis::host::ORIGIN).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let (mut to, mut from) = (c.stdin.take().unwrap(), c.stdout.take().unwrap());
    send(&mut to, json!({"type": "hello", "id": "la-1", "email": "a@ornek.com"}));
    assert_eq!(get(&mut from)["type"], "ready");
    let file = h.0.join("kok/kopru/la-1.json");
    let r: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600); }
    let dial = |key: &str| { let mut s = BufReader::new(TcpStream::connect(("127.0.0.1", r["port"].as_u64().unwrap() as u16)).unwrap()); s.get_mut().write_all(format!("{key}\n").as_bytes()).unwrap(); let mut l = String::new(); let _ = s.read_line(&mut l); (s, l) };
    // Bir web sayfasının isteği ve yanlış anahtar: cevapsız kapanır.
    assert_eq!(dial("POST / HTTP/1.1").1, "");
    assert_eq!(dial(&"0".repeat(64)).1, "");
    let (mut s, proof) = dial(r["key"].as_str().unwrap());
    assert_eq!(proof.trim(), r["proof"].as_str().unwrap());
    s.get_mut().write_all(b"{\"method\":\"open\",\"params\":{\"url\":\"u\"}}\n").unwrap();
    let ask = get(&mut from);
    assert_eq!((&ask["method"], &ask["params"]["url"]), (&json!("open"), &json!("u")));
    send(&mut to, json!({"type": "result", "id": ask["id"], "result": {"tab": 7}}));
    let mut l = String::new();
    s.read_line(&mut l).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&l).unwrap(), json!({"result": {"tab": 7}}));
    // Silinen kayıt geri gelir.
    fs::remove_file(&file).unwrap();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !file.exists() { assert!(std::time::Instant::now() < end, "kayıt geri yazılmadı"); std::thread::sleep(std::time::Duration::from_millis(100)) }
    // Chrome kapanınca süreç biter, kaydı kalmaz.
    drop(to);
    assert!(c.wait().unwrap().success());
    assert!(!file.exists());
}
