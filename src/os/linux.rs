use std::error::Error;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::{home, native_host_in, quote};

fn quiet(program: &str) -> Command {
    let mut c = Command::new(program);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn notify(text: &str) {
    // Gövdede biçim etiketi yorumlanabilir: sayfadan gelen yazı düz kalsın.
    let _ = quiet("notify-send").args(["--app-name=Limit Akış", "--", "Limit Akış", &esc(text)]).status();
}

/// Pencere gösterilemezse ya da 10 dakika yanıtlanmazsa onay yoktur.
pub fn approve(text: &str) -> bool {
    let zenity = quiet("zenity").args(["--question", "--no-markup", "--title=Limit Akış", "--ok-label=Devam", "--cancel-label=Vazgeç", "--timeout=600"]).arg(format!("--text={text}")).status();
    if let Ok(s) = zenity {
        return s.success();
    }
    let rich = format!("<qt>{}</qt>", esc(text).replace('\n', "<br>"));
    let Ok(mut c) = quiet("kdialog").args(["--title", "Limit Akış", "--yes-label", "Devam", "--no-label", "Vazgeç", "--yesno", &rich]).spawn() else { return false };
    let end = Instant::now() + Duration::from_secs(600);
    while Instant::now() < end {
        match c.try_wait() {
            Ok(None) => sleep(Duration::from_millis(200)),
            r => return r.is_ok_and(|s| s.is_some_and(|s| s.success())),
        }
    }
    let _ = c.kill();
    let _ = c.wait();
    false
}

/// Bu süreç yaşadıkça boşta uyku olmaz; systemd yoksa etkisizdir.
pub fn keep_awake() {
    let _ = quiet("systemd-inhibit").args(["--what=idle", "--who=limit-akis", "--why=Akış çalışıyor", "tail", "-f", "/dev/null"]).arg(format!("--pid={}", std::process::id())).spawn();
}

/// Adresi ya da klasörü varsayılan programda açar. xdg-open bazen tarayıcı kapanana dek bekler; hatayı ilk saniyede verir.
pub fn open(what: &Path) -> io::Result<()> {
    let mut c = quiet("xdg-open").arg(what).spawn()?;
    for _ in 0..10 {
        if let Some(s) = c.try_wait()? {
            return if s.success() { Ok(()) } else { Err(io::Error::other("xdg-open açamadı")) };
        }
        sleep(Duration::from_millis(100));
    }
    std::thread::spawn(move || c.wait());
    Ok(())
}

fn config() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(".config"))
}

pub fn orca() -> PathBuf {
    config().join("orca/claude-profiles")
}

/// Dakikada bir bakan systemd kullanıcı zamanlayıcısı; o yoksa crontab satırı.
pub fn clock(label: &str, bin: &Path, on: bool) -> Result<(), Box<dyn Error>> {
    let label: String = label.chars().map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '-' }).collect();
    let bin = bin.display().to_string();
    if bin.contains('\n') || super::env().any(|(_, v)| v.contains('\n')) {
        return Err("yolda satır sonu olamaz".into());
    }
    let dir = config().join("systemd/user");
    let timer = format!("{label}.timer");
    let q = |s: &str| format!("\"{}\"", s.replace('\\', r"\\").replace('"', "\\\"").replace('%', "%%"));
    let env: String = super::env().map(|(k, v)| format!("Environment={}\n", q(&format!("{k}={v}")))).collect();
    let units = [
        (dir.join(format!("{label}.service")), format!("[Unit]\nDescription=Limit Akış saati\n\n[Service]\nType=oneshot\n{env}ExecStart={} calistir --saat\n", q(&bin))),
        (dir.join(&timer), "[Unit]\nDescription=Limit Akış saati\n\n[Timer]\nOnCalendar=minutely\nAccuracySec=1s\n\n[Install]\nWantedBy=timers.target\n".to_string()),
    ];
    if on && units.iter().all(|(f, text)| fs::read_to_string(f).is_ok_and(|t| t == *text)) {
        return Ok(());
    }
    let systemctl = |args: &[&str]| quiet("systemctl").arg("--user").args(args).status().is_ok_and(|s| s.success());
    if on && systemctl(&["daemon-reload"]) {
        fs::create_dir_all(&dir)?;
        for (f, text) in &units {
            fs::write(f, text)?;
        }
        if systemctl(&["daemon-reload"]) && systemctl(&["enable", "--now", &timer]) {
            let _ = cron(&label, None);
            return Ok(());
        }
    }
    if units.iter().any(|(f, _)| f.exists()) {
        systemctl(&["disable", "--now", &timer]);
        for (f, _) in &units {
            let _ = fs::remove_file(f);
        }
        systemctl(&["daemon-reload"]);
    }
    // cron oturumun ekranını bilmez; bildirim ve onay penceresi için gerekir.
    let screen = ["DISPLAY", "WAYLAND_DISPLAY", "XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS"].into_iter().filter_map(|k| Some((k, std::env::var(k).ok().filter(|v| !v.contains('\n'))?)));
    let env: String = super::env().chain(screen).map(|(k, v)| format!("{k}={} ", quote(&v))).collect();
    let line = format!("* * * * * {} >/dev/null 2>&1", format!("{env}{} calistir --saat", quote(&bin)).replace('%', r"\%"));
    cron(&label, on.then_some(line))
}

/// Yalnız sonu `# label` olan satırı değiştirir; kullanıcının öbür satırları kalır.
fn cron(label: &str, line: Option<String>) -> Result<(), Box<dyn Error>> {
    let read = Command::new("crontab").arg("-l").env("LC_ALL", "C").stdin(Stdio::null()).output();
    let before = match read {
        Ok(o) if o.status.success() => String::from_utf8(o.stdout)?,
        Ok(o) if String::from_utf8_lossy(&o.stderr).contains("no crontab") => String::new(),
        _ if line.is_none() => return Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => return Err("ne systemd kullanıcı oturumu ne de crontab var".into()),
        // Okunamayan crontab'ın üzerine yazılmaz.
        _ => return Err("crontab okunamadı".into()),
    };
    let mark = format!(" # {label}");
    let mut after: String = before.lines().filter(|l| !l.ends_with(&mark)).map(|l| format!("{l}\n")).collect();
    if let Some(line) = line {
        after += &format!("{line}{mark}\n");
    }
    if after == before {
        return Ok(());
    }
    let mut c = Command::new("crontab").arg("-").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    c.stdin.take().ok_or("crontab girdisi yok")?.write_all(after.as_bytes())?;
    if c.wait()?.success() { Ok(()) } else { Err("crontab zamanlayıcıyı almadı".into()) }
}

pub fn native_host(name: &str, text: Option<&str>) -> io::Result<()> {
    native_host_in(&config(), &["google-chrome", "chromium", "BraveSoftware/Brave-Browser", "microsoft-edge"], name, text)
}
