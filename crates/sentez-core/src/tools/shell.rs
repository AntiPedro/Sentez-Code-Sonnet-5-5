//! bash aracı: zaman aşımlı, çıktısı kırpılan komut çalıştırma + güvenli komut tespiti.

use super::{num_arg, str_arg, truncate_middle, ToolCtx, ToolOutput, MAX_MODEL_OUTPUT};
use serde_json::Value;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

const SAFE: &[&str] = &[
    "ls", "pwd", "cat", "head", "tail", "wc", "echo", "grep", "rg", "which", "whoami", "date", "tree", "du", "df", "stat", "file", "uname",
    "basename", "dirname", "realpath", "sort", "uniq", "cut", "diff", "type", "hostname", "id", "true",
];

const SAFE_GIT: &[&str] = &["status", "diff", "log", "show", "branch", "remote", "rev-parse", "ls-files", "blame", "describe", "tag"];

/// Salt okunur olduğu bilinen komutlar sormadan çalışır.
pub fn is_safe_command(cmd: &str) -> bool {
    let c = cmd.trim();
    if c.is_empty() {
        return false;
    }
    // yönlendirme, alt kabuk, arka plan → güvenli sayma
    if c.contains('>') || c.contains('<') || c.contains('`') || c.contains("$(") || c.contains('\n') || c.contains("&>") {
        return false;
    }
    let normalized = c.replace("&&", ";").replace("||", ";").replace('|', ";");
    if normalized.contains('&') {
        return false;
    }
    for seg in normalized.split(';') {
        let seg = seg.trim();
        if seg.is_empty() {
            continue;
        }
        let mut it = seg.split_whitespace();
        let first = it.next().unwrap_or("");
        let rest: Vec<&str> = it.collect();
        let ok = if first == "git" {
            let sub = rest.iter().find(|a| !a.starts_with('-')).copied().unwrap_or("");
            SAFE_GIT.contains(&sub) && !rest.iter().any(|a| *a == "-D" || *a == "--delete" || a.starts_with("--output"))
        } else if first == "find" {
            !rest.iter().any(|a| matches!(*a, "-exec" | "-execdir" | "-delete" | "-ok" | "-fprint"))
        } else if first == "sort" {
            !rest.contains(&"-o")
        } else {
            SAFE.contains(&first)
        };
        if !ok {
            return false;
        }
    }
    true
}

pub async fn bash(args: &Value, ctx: &ToolCtx) -> ToolOutput {
    let Some(cmd) = str_arg(args, "command") else { return ToolOutput::err("command gerekli") };
    let secs = num_arg(args, "timeout_secs").unwrap_or(120).clamp(1, 600);

    let mut c = if cfg!(windows) {
        let mut c = Command::new("powershell");
        let wrapped = format!("[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; $ProgressPreference='SilentlyContinue'; {cmd}");
        c.args(["-NoProfile", "-NonInteractive", "-Command", &wrapped]);
        c
    } else {
        let mut c = Command::new("bash");
        c.arg("-c").arg(&cmd);
        c
    };
    c.current_dir(&ctx.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("PAGER", "cat")
        .env("GIT_PAGER", "cat")
        .env("NO_COLOR", "1")
        .env("TERM", "dumb");

    #[cfg(windows)]
    c.creation_flags(0x0800_0000); // konsol penceresi açma

    let child = match c.spawn() {
        Ok(ch) => ch,
        Err(e) => {
            // bash yoksa sh'e düş
            if !cfg!(windows) {
                match Command::new("sh")
                    .arg("-c")
                    .arg(&cmd)
                    .current_dir(&ctx.cwd)
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .kill_on_drop(true)
                    .spawn()
                {
                    Ok(ch) => ch,
                    Err(e2) => return ToolOutput::err(format!("Komut başlatılamadı: {e2}")),
                }
            } else {
                return ToolOutput::err(format!("Komut başlatılamadı: {e}"));
            }
        }
    };

    let started = std::time::Instant::now();
    let res = tokio::time::timeout(Duration::from_secs(secs), child.wait_with_output()).await;
    let out = match res {
        Err(_) => {
            return ToolOutput::err(format!("Komut {secs} sn içinde bitmedi ve sonlandırıldı. Daha uzun timeout_secs ver ya da komutu arka plana alma; etkileşimli komut çalıştırma."));
        }
        Ok(Err(e)) => return ToolOutput::err(format!("Komut hatası: {e}")),
        Ok(Ok(o)) => o,
    };

    let mut text = String::new();
    text.push_str(&String::from_utf8_lossy(&out.stdout));
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !stderr.trim().is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&stderr);
    }
    let code = out.status.code().unwrap_or(-1);
    let elapsed = started.elapsed().as_secs_f32();
    let body = truncate_middle(text.trim_end(), MAX_MODEL_OUTPUT);
    let model =
        if body.is_empty() { format!("(çıktı yok)\n[çıkış kodu: {code}]") } else { format!("{body}\n[çıkış kodu: {code}]") };
    let display = if body.is_empty() { format!("(çıktı yok) · {elapsed:.1}s") } else { body };
    let mut o = ToolOutput::ok(model, display);
    o.is_error = code != 0;
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn safe_detection() {
        assert!(is_safe_command("ls -la"));
        assert!(is_safe_command("git status && git diff"));
        assert!(is_safe_command("cat a.txt | grep foo | wc -l"));
        assert!(!is_safe_command("rm -rf /"));
        assert!(!is_safe_command("ls > out.txt"));
        assert!(!is_safe_command("echo $(rm x)"));
        assert!(!is_safe_command("git push"));
        assert!(!is_safe_command("find . -delete"));
        assert!(!is_safe_command("ls; rm x"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn runs_command() {
        let ctx = ToolCtx::new(std::env::temp_dir());
        let r = bash(&json!({"command":"echo merhaba; exit 3"}), &ctx).await;
        assert!(r.model.contains("merhaba"));
        assert!(r.is_error);
        assert!(r.model.contains("çıkış kodu: 3"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn times_out() {
        let ctx = ToolCtx::new(std::env::temp_dir());
        let r = bash(&json!({"command":"sleep 5","timeout_secs":1}), &ctx).await;
        assert!(r.is_error);
    }
}
