use std::fs::{self, DirBuilder, OpenOptions, Permissions};
use std::io::{self, Read};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::Duration;

pub const CLAUDE: &[&str] = &["claude"];

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).expect("HOME tanımlı değil")
}

pub fn bridge(socket: &Path, limit: Duration) -> io::Result<UnixStream> {
    let s = UnixStream::connect(socket)?;
    s.set_read_timeout(Some(limit))?;
    Ok(s)
}

/// Yalnız bu kullanıcının girebildiği klasör.
pub fn private_dir(dir: &Path) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)
}

pub fn make_private(dir: &Path) -> io::Result<()> {
    fs::set_permissions(dir, Permissions::from_mode(0o700))
}

/// Yazmak için; yeni dosyayı yalnız bu kullanıcı okuyabilir.
pub fn private_file() -> OpenOptions {
    let mut o = OpenOptions::new();
    o.write(true).create(true).mode(0o600);
    o
}

pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}

/// Kurulu programı yenisiyle değiştirir.
pub fn swap(new: &Path, bin: &Path) -> io::Result<()> {
    fs::rename(new, bin)
}

pub fn canonical(p: &Path) -> io::Result<PathBuf> {
    fs::canonicalize(p)
}

pub fn file_name(name: &str) -> String {
    name.into()
}

pub fn random(key: &mut [u8]) -> io::Result<()> {
    fs::File::open("/dev/urandom")?.read_exact(key)
}

/// Oturumdan ve terminalden kopuk başlatır.
pub fn detach(c: &mut Command) -> io::Result<Child> {
    // SAFETY: setsid, fork ile exec arasında çağrılabilir (async-signal-safe).
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    c.spawn()
}

pub fn init() {}

/// Hook'un ayar dosyasındaki komutu: işaret kabukta yorumdur.
pub fn hook(bin: &Path, mark: &str) -> String {
    format!("{} tetik # {mark}", quote(&bin.display().to_string()))
}

pub fn hook_args(_: &str) -> Option<Vec<String>> {
    None
}

pub(super) fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

pub fn local(secs: i64) -> libc::tm {
    let secs = secs as _;
    // SAFETY: tm düz veridir; localtime_r yalnız verilen yere yazar.
    unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&secs, &mut t);
        t
    }
}

/// Taşan günleri düzeltir.
pub fn stamp(mut t: libc::tm) -> i64 {
    // SAFETY: t geçerli bir tm'dir.
    unsafe { libc::mktime(&mut t) as i64 }
}

/// Tarayıcıların veri klasörlerine yerel mesajlaşma kaydı yazar ya da siler; kurulu olmayan tarayıcı atlanır.
pub(super) fn native_host_in(base: &Path, browsers: &[&str], name: &str, text: Option<&str>) -> io::Result<()> {
    for data in browsers.iter().map(|b| base.join(b)) {
        let dir = data.join("NativeMessagingHosts");
        let file = dir.join(format!("{name}.json"));
        match text {
            Some(t) if data.is_dir() => {
                fs::create_dir_all(&dir)?;
                fs::write(file, t)?;
            }
            None if file.exists() => fs::remove_file(file)?,
            _ => {}
        }
    }
    Ok(())
}
