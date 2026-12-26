//! Yerel saat: tetikleyicilerin zamanı ve {{bugun}}, {{saat}} değerleri.

fn local(ms: u64) -> libc::tm {
    let secs = (ms / 1000) as libc::time_t;
    // SAFETY: tm düz veridir; localtime_r yalnız verilen yere yazar.
    unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&secs, &mut t);
        t
    }
}

fn stamp(mut t: libc::tm) -> u64 {
    t.tm_isdst = -1;
    // SAFETY: t geçerli bir tm'dir; mktime taşan günleri düzeltir.
    unsafe { libc::mktime(&mut t) as u64 * 1000 }
}

/// now'ın yerel gününde bu saat (ms).
pub fn today_at(now: u64, hour: i32, min: i32) -> u64 {
    let mut t = local(now);
    (t.tm_hour, t.tm_min, t.tm_sec) = (hour, min, 0);
    stamp(t)
}

/// Haftanın günü (1: pazartesi … 7: pazar) ve günün dakikası.
pub fn day_and_minute(now: u64) -> (u8, i32) {
    let t = local(now);
    (((t.tm_wday + 6) % 7 + 1) as u8, t.tm_hour * 60 + t.tm_min)
}

/// `saat`, `bugun`, `bugun-7`, `bugun+1|yyyy-aa-gg`.
pub fn value(name: &str, now: u64) -> Option<String> {
    if name == "saat" {
        let t = local(now);
        return Some(format!("{:02}:{:02}", t.tm_hour, t.tm_min));
    }
    let (day, shape) = name.split_once('|').unwrap_or((name, "gg.aa.yyyy"));
    let by = day.trim().strip_prefix("bugun")?.replace(' ', "");
    let by: i32 = if by.is_empty() { 0 } else if by.starts_with(['+', '-']) { by.parse().ok().filter(|n: &i32| n.abs() <= 36_500)? } else { return None };
    let mut t = local(now);
    // Öğlen: yaz saati geçişi günü kaydırmasın.
    (t.tm_hour, t.tm_min, t.tm_sec) = (12, 0, 0);
    t.tm_mday += by;
    let t = local(stamp(t));
    Some(shape.trim().replace("yyyy", &format!("{:04}", t.tm_year + 1900)).replace("aa", &format!("{:02}", t.tm_mon + 1)).replace("gg", &format!("{:02}", t.tm_mday)))
}
