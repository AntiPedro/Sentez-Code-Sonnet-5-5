//! Küçük yardımcılar: tarih, sayı biçimleme, metin kırpma.

/// Unix saniyesinden "YYYY-MM-DD" (UTC), harici bağımlılık olmadan.
pub fn date_from_unix(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    // Howard Hinnant'ın civil_from_days algoritması
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// 12345 -> "12.3k"
pub fn fmt_tokens(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1000 {
        format!("{:.1}k", n as f64 / 1000.0)
    } else {
        n.to_string()
    }
}

pub fn fmt_duration(secs: u64) -> String {
    if secs >= 3600 {
        format!("{}s {}dk", secs / 3600, (secs % 3600) / 60)
    } else if secs >= 60 {
        format!("{}dk {}sn", secs / 60, secs % 60)
    } else {
        format!("{secs}sn")
    }
}

/// Kullanıcı dizinini `~` ile kısaltır.
pub fn tilde(p: &std::path::Path) -> String {
    if let Some(h) = dirs::home_dir() {
        if let Ok(rest) = p.strip_prefix(&h) {
            return if rest.as_os_str().is_empty() { "~".to_string() } else { format!("~/{}", rest.display()) };
        }
    }
    p.display().to_string()
}

/// Windows'ta GUI uygulamasından alt süreç başlatırken konsol penceresi açılmasın.
#[allow(unused_variables)]
pub fn hide_window(c: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(date_from_unix(0), "1970-01-01");
        assert_eq!(date_from_unix(1_709_164_800), "2024-02-29");
    }

    #[test]
    fn tokens() {
        assert_eq!(fmt_tokens(950), "950");
        assert_eq!(fmt_tokens(12_300), "12.3k");
    }
}
