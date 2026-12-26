use std::error::Error;
use std::ffi::{OsStr, c_void};
use std::fs::{self, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::ptr::null;
use std::thread::sleep;
use std::time::Duration;

use crate::store::root;

/// npm ile kurulan Claude Code bir .cmd'dir.
pub const CLAUDE: &[&str] = &["claude", "claude.cmd"];

const NO_WINDOW: u32 = 0x0800_0000;
const NEW_GROUP: u32 = 0x0000_0200;
const BREAKAWAY: u32 = 0x0100_0000;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetHandleInformation(handle: *mut c_void, mask: u32, flags: u32) -> i32;
    fn SetThreadExecutionState(flags: u32) -> u32;
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(window: *const c_void, verb: *const u16, file: *const u16, args: *const u16, dir: *const u16, show: i32) -> isize;
}
#[link(name = "bcrypt")]
unsafe extern "system" {
    fn BCryptGenRandom(algorithm: *const c_void, buffer: *mut u8, len: u32, flags: u32) -> i32;
}
unsafe extern "C" {
    #[link_name = "_mktime64"]
    fn mktime(t: *mut libc::tm) -> i64;
}

pub fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).expect("USERPROFILE tanımlı değil")
}

/// Rustca, köprüyü Windows'ta açmaz; orada yalnız kendi eklentimiz vardır.
pub fn bridge(_: &Path, _: Duration) -> io::Result<io::Empty> {
    Err(io::ErrorKind::Unsupported.into())
}

/// Kullanıcı klasörünün izinleri miras kalır: başka kullanıcılar okuyamaz.
pub fn private_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)
}

pub fn make_private(_: &Path) -> io::Result<()> {
    Ok(())
}

pub fn private_file() -> OpenOptions {
    let mut o = OpenOptions::new();
    o.write(true).create(true);
    o
}

/// Virüs tarayıcısı ya da okuyan bir süreç dosyayı bir an tutabilir.
pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    for _ in 0..20 {
        match fs::rename(from, to) {
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) => sleep(Duration::from_millis(50)),
            r => return r,
        }
    }
    fs::rename(from, to)
}

/// Çalışan programın üzerine yazılamaz ama adı değiştirilebilir; eskisi sonraki kurulumda silinir.
pub fn swap(new: &Path, bin: &Path) -> io::Result<()> {
    let dir = bin.parent().unwrap_or(Path::new("."));
    for f in fs::read_dir(dir)?.flatten().filter(|f| f.file_name().to_string_lossy().starts_with("eski-")) {
        let _ = fs::remove_file(f.path());
    }
    let old = dir.join(format!("eski-{}.exe", crate::store::now()));
    if bin.exists() {
        rename(bin, &old)?;
    }
    rename(new, bin).inspect_err(|_| { let _ = fs::rename(&old, bin); })?;
    let _ = fs::remove_file(old);
    Ok(())
}

/// `\\?\C:\…` biçimini başka programlar tanımayabilir.
pub fn canonical(p: &Path) -> io::Result<PathBuf> {
    let p = fs::canonicalize(p)?;
    let plain = p.to_str().and_then(|s| s.strip_prefix(r"\\?\")).filter(|s| !s.starts_with("UNC")).map(PathBuf::from);
    Ok(plain.unwrap_or(p))
}

pub fn file_name(name: &str) -> String {
    let name: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    let stem = name.split('.').next().unwrap_or_default().trim().to_uppercase();
    let port = stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit());
    if port || matches!(&*stem, "CON" | "PRN" | "AUX" | "NUL") { format!("_{name}") } else { name }
}

pub fn random(key: &mut [u8]) -> io::Result<()> {
    // SAFETY: yalnız key'in içine yazar; 2: sistemin kendi üreteci.
    let r = unsafe { BCryptGenRandom(null(), key.as_mut_ptr(), key.len() as u32, 2) };
    if r == 0 { Ok(()) } else { Err(io::Error::other("rastgele sayı alınamadı")) }
}

/// Oturumdan ve terminalden kopuk, penceresiz başlatır.
pub fn detach(c: &mut Command) -> io::Result<Child> {
    // Akış, hook'un borularını açık tutmasın: Claude Code onların kapanmasını bekler.
    for h in [io::stdin().as_raw_handle(), io::stdout().as_raw_handle(), io::stderr().as_raw_handle()] {
        // SAFETY: kendi tutamacımızın yalnız miras bayrağını kaldırır; geçersizse hata döner.
        unsafe { SetHandleInformation(h, 1, 0) };
    }
    // İş nesnesi ayrılmaya izin vermiyorsa onun içinde başlar.
    c.creation_flags(NO_WINDOW | NEW_GROUP | BREAKAWAY).spawn().or_else(|_| c.creation_flags(NO_WINDOW | NEW_GROUP).spawn())
}

pub fn init() {
    // Git Bash'in TZ değerini C kitaplığı yanlış okur; sistemin saat dilimi geçerli olsun.
    // SAFETY: main'in başı, henüz başka iş parçacığı yok.
    unsafe { std::env::remove_var("TZ") }
}

/// Kabuk (Git Bash ya da PowerShell) kullanılmaz: program doğrudan, hook_args ile başlar.
pub fn hook(bin: &Path, _: &str) -> String {
    bin.display().to_string()
}

pub fn hook_args(mark: &str) -> Option<Vec<String>> {
    Some(vec!["tetik".into(), mark.into()])
}

pub fn local(secs: i64) -> libc::tm {
    // SAFETY: tm düz veridir; localtime_s yalnız verilen yere yazar.
    unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_s(&mut t, &secs);
        t
    }
}

/// Taşan günleri düzeltir.
pub fn stamp(mut t: libc::tm) -> i64 {
    // SAFETY: t geçerli bir tm'dir.
    unsafe { mktime(&mut t) }
}

fn system(program: &str) -> PathBuf {
    std::env::var_os("SystemRoot").map_or_else(|| r"C:\Windows".into(), PathBuf::from).join("System32").join(program)
}

/// Yazı betiğe karışmaz, ortam değişkeniyle gider.
fn powershell(script: &str, text: &str) -> String {
    let out = Command::new(system(r"WindowsPowerShell\v1.0\powershell.exe")).args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("LIMIT_AKIS_YAZI", text).creation_flags(NO_WINDOW).stdin(Stdio::null()).stderr(Stdio::null()).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

pub fn notify(text: &str) {
    powershell(r"$m = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
$x = $m::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02)
$t = $x.GetElementsByTagName('text')
[void]$t.Item(0).AppendChild($x.CreateTextNode('Limit Akış'))
[void]$t.Item(1).AppendChild($x.CreateTextNode($env:LIMIT_AKIS_YAZI))
$n = New-Object Windows.UI.Notifications.ToastNotification $x
$m::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe').Show($n)", text);
}

/// Pencere gösterilemezse ya da 10 dakika yanıtlanmazsa onay yoktur. 6: Evet; 0x50024: Evet/Hayır, soru simgesi, en önde.
pub fn approve(text: &str) -> bool {
    powershell("(New-Object -ComObject WScript.Shell).Popup($env:LIMIT_AKIS_YAZI, 600, 'Limit Akış', 0x50024)", text) == "6"
}

/// Çağıran iş parçacığı yaşadıkça boşta uyku olmaz.
pub fn keep_awake() {
    // SAFETY: yalnız bayrak alır (ES_CONTINUOUS | ES_SYSTEM_REQUIRED).
    unsafe { SetThreadExecutionState(0x8000_0001) };
}

/// Adresi ya da klasörü varsayılan programda açar.
pub fn open(what: &Path) -> io::Result<()> {
    let wide = |s: &OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (verb, what) = (wide("open".as_ref()), wide(what.as_os_str()));
    // SAFETY: iki dizi de sıfırla biter ve çağrı boyunca yaşar.
    let r = unsafe { ShellExecuteW(null(), verb.as_ptr(), what.as_ptr(), null(), null(), 1) };
    if r > 32 { Ok(()) } else { Err(io::Error::other("açılamadı")) }
}

pub fn orca() -> PathBuf {
    std::env::var_os("APPDATA").map_or_else(|| home().join(r"AppData\Roaming"), PathBuf::from).join(r"orca\claude-profiles")
}

/// Dakikada bir bakan Zamanlanmış Görev. Kurulan tanım saat.xml'de durur: değişmeyince schtasks çağrılmaz.
pub fn clock(label: &str, bin: &Path, on: bool) -> Result<(), Box<dyn Error>> {
    let file = root().join("saat.xml");
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    // Sondaki ters bölü tırnağı kaçırmasın.
    let quote = |s: &str| format!("\"{s}{}\"", "\\".repeat(s.len() - s.trim_end_matches('\\').len()));
    let env: String = super::env().map(|(k, v)| format!(" {}", quote(&format!("{k}={v}")))).collect();
    let user = std::env::var("USERDOMAIN").and_then(|d| Ok(format!("<UserId>{}</UserId>", esc(&format!("{d}\\{}", std::env::var("USERNAME")?))))).unwrap_or_default();
    // conhost --headless: her dakika konsol penceresi görünüp kaybolmasın.
    let xml = format!(r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<Triggers><TimeTrigger><Repetition><Interval>PT1M</Interval></Repetition><StartBoundary>2020-01-01T00:00:00</StartBoundary></TimeTrigger></Triggers>
<Principals><Principal id="Author">{user}<LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><StartWhenAvailable>true</StartWhenAvailable><ExecutionTimeLimit>PT0S</ExecutionTimeLimit></Settings>
<Actions Context="Author"><Exec><Command>{}</Command><Arguments>{}</Arguments></Exec></Actions>
</Task>
"#, esc(&system("conhost.exe").display().to_string()), esc(&format!("--headless {} calistir --saat{env}", quote(&bin.display().to_string()))));
    let xml: Vec<u8> = "\u{feff}".encode_utf16().chain(xml.encode_utf16()).flat_map(u16::to_le_bytes).collect();
    let now = fs::read(&file).ok();
    if now.as_deref() == on.then_some(&xml[..]) {
        return Ok(());
    }
    let name = file_name(label);
    let schtasks = |args: &[&OsStr]| Command::new(system("schtasks.exe")).args(args).creation_flags(NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    if on {
        fs::write(&file, xml)?;
        if !schtasks(&["/Create".as_ref(), "/F".as_ref(), "/TN".as_ref(), name.as_ref(), "/XML".as_ref(), file.as_ref()])?.success() {
            fs::remove_file(&file)?;
            return Err("Görev Zamanlayıcı görevi almadı".into());
        }
    } else {
        schtasks(&["/Delete".as_ref(), "/F".as_ref(), "/TN".as_ref(), name.as_ref()])?;
        fs::remove_file(&file)?;
    }
    Ok(())
}

/// Kayıt dosyası kökte durur; tarayıcılar yerini kayıt defterinden (yalnız bu kullanıcı) öğrenir.
pub fn native_host(name: &str, text: Option<&str>) -> io::Result<()> {
    let file = root().join(format!("{name}.json"));
    if let Some(t) = text {
        fs::write(&file, t)?;
    }
    for browser in [r"Google\Chrome", "Chromium", r"Microsoft\Edge"] {
        let key = format!(r"HKCU\Software\{browser}\NativeMessagingHosts\{name}");
        let mut c = Command::new(system("reg.exe"));
        if text.is_some() { c.args(["add", &key, "/ve", "/t", "REG_SZ", "/f", "/d"]).arg(&file) } else { c.args(["delete", &key, "/f"]) };
        let ok = c.creation_flags(NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status()?.success();
        if text.is_some() && !ok {
            return Err(io::Error::other("Chrome kaydı yazılamadı"));
        }
    }
    if text.is_none() { let _ = fs::remove_file(file); }
    Ok(())
}
