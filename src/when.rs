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

/// Limit mesajındaki yenilenme anı (ms): "resets 7pm", "resets Dec 28 at 3:30pm (Europe/Istanbul)", "resets in 2h 5m". Okunamazsa None.
pub fn reset(message: &str, now: u64) -> Option<u64> {
    let text = message.to_lowercase();
    let rest = &text[text.rfind("resets")? + 6..];
    let rest = rest.split(['(', '\n', '"', '\\', '·']).next()?.replace(',', " ");
    let mut words = rest.split_whitespace().map(|w| w.trim_end_matches('.')).filter(|w| !matches!(*w, "at" | "on")).peekable();
    if words.next_if_eq(&"in").is_some() {
        let all: String = words.collect();
        let (mut ms, mut n) = (0, String::new());
        for c in all.chars() {
            match c {
                '0'..='9' => n.push(c),
                _ if n.is_empty() => {} // birimin kalan harfleri: "hours"
                _ => {
                    let unit = match c { 'd' => 86_400_000, 'h' => 3_600_000, 'm' => 60_000, 's' => 1_000, _ => return None };
                    ms += std::mem::take(&mut n).parse::<u64>().ok().filter(|n| *n < 10_000)? * unit;
                }
            }
        }
        return (ms > 0).then_some(now + ms);
    }
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    const DAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
    let (mut month, mut day, mut weekday, mut time) = (None, None, None, None);
    while let Some(w) = words.next() {
        let digits = w.find(|c: char| !c.is_ascii_digit()).unwrap_or(w.len());
        let head = w.get(..3).unwrap_or(w);
        if digits == 0 {
            month = month.or(MONTHS.iter().position(|m| *m == head));
            weekday = weekday.or(DAYS.iter().position(|d| *d == head));
        } else if month.is_some() && day.is_none() {
            day = w[..digits].parse::<i32>().ok().filter(|d| (1..=31).contains(d));
        } else if time.is_none() && digits <= 2 {
            let half = if w.ends_with("am") || w.ends_with("pm") { &w[w.len() - 2..] } else { words.next_if(|n| matches!(*n, "am" | "pm")).unwrap_or("") };
            let (h, m) = w.trim_end_matches(['a', 'p', 'm']).split_once(':').unwrap_or((&w[..digits], "0"));
            let (h, m) = (h.parse::<i32>().ok()?, m.parse::<i32>().ok()?);
            let h = match half { "" if w.contains(':') => h, "" => return None, half => {
                if !(1..=12).contains(&h) { return None }
                h % 12 + if half == "pm" { 12 } else { 0 }
            } };
            time = ((0..24).contains(&h) && (0..60).contains(&m)).then_some((h, m));
        }
    }
    let (h, m) = time?;
    let mut t = local(now);
    (t.tm_hour, t.tm_min, t.tm_sec) = (h, m, 0);
    if let Some(month) = month {
        (t.tm_mon, t.tm_mday) = (month as i32, day?);
        // Aralıkta "Jan 2": gelecek yıl.
        if stamp(t) + 86_400_000 < now { t.tm_year += 1 }
    } else if let Some(d) = weekday {
        t.tm_mday += (d as i32 - t.tm_wday).rem_euclid(7);
        if stamp(t) <= now { t.tm_mday += 7 }
    } else if stamp(t) <= now {
        t.tm_mday += 1;
    }
    Some(stamp(t))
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
