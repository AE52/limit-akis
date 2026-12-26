//! İşletim sistemine bağlı her şey: köprü bağlantısı, zamanlayıcı, bildirim, onay, dosya izinleri, yerel saat.

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(all(unix, not(target_os = "macos")))]
mod linux;
#[cfg(all(unix, not(target_os = "macos")))]
pub use linux::*;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

/// Zamanlayıcının başlattığı sürece aktarılan ayarlar.
const ENV: [&str; 3] = ["LIMIT_AKIS_DIR", "LIMIT_AKIS_QUIET", "LIMIT_AKIS_SOCKET"];

fn env() -> impl Iterator<Item = (&'static str, String)> {
    ENV.into_iter().filter_map(|k| Some((k, std::env::var(k).ok()?)))
}

/// Zamanlayıcısı ortam değişkeni taşıyamayan sistemde (Windows) ayarlar AD=DEĞER olarak gelir. Yalnız main başında çağrılır.
pub fn take_env(pairs: &[&str]) {
    for (k, v) in pairs.iter().filter_map(|p| p.split_once('=')).filter(|(k, _)| ENV.contains(k)) {
        // SAFETY: henüz başka iş parçacığı yok.
        unsafe { std::env::set_var(k, v) }
    }
}
