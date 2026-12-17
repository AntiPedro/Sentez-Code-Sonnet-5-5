//! Dosya araçları: read_file, write_file, edit_file, list_dir.

use super::{bool_arg, num_arg, str_arg, OutKind, ToolCtx, ToolOutput};
use serde_json::Value;

const MAX_LINE_CHARS: usize = 2000;
const DEFAULT_LIMIT: usize = 2000;
const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;

fn looks_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8192).any(|&b| b == 0)
}

pub fn read_file(args: &Value, ctx: &ToolCtx) -> ToolOutput {
    let Some(p) = str_arg(args, "path") else { return ToolOutput::err("path gerekli") };
    let path = ctx.resolve(&p);
    let meta = match std::fs::metadata(&path) {
        Ok(m) => m,
        Err(e) => return ToolOutput::err(format!("{} okunamadı: {e}", ctx.rel(&path))),
    };
    if meta.is_dir() {
        return ToolOutput::err(format!("{} bir dizin; list_dir kullan", ctx.rel(&path)));
    }
    if meta.len() > MAX_FILE_BYTES {
        return ToolOutput::err("Dosya çok büyük (>20MB). grep ile içinde ara ya da bash ile parça parça oku.");
    }
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => return ToolOutput::err(format!("Okuma hatası: {e}")),
    };
    if looks_binary(&bytes) {
        return ToolOutput::err(format!("{} ikili bir dosya; metin olarak okunamaz", ctx.rel(&path)));
    }
    let text = String::from_utf8_lossy(&bytes);
    ctx.read_files.lock().unwrap().insert(ToolCtx::key(&path));

    let offset = num_arg(args, "offset").unwrap_or(1).max(1) as usize;
    let limit = num_arg(args, "limit").map(|l| l as usize).unwrap_or(DEFAULT_LIMIT).max(1);
    let lines: Vec<&str> = text.lines().collect();
    let total = lines.len();
    if total == 0 {
        return ToolOutput::ok("(dosya boş)", "dosya boş");
    }
    if offset > total {
        return ToolOutput::err(format!("offset ({offset}) dosya uzunluğunu ({total} satır) aşıyor"));
    }
    let end = (offset - 1 + limit).min(total);
    let width = end.to_string().len();
    let mut out = String::new();
    for (i, l) in lines[offset - 1..end].iter().enumerate() {
        let n = offset + i;
        let l = if l.chars().count() > MAX_LINE_CHARS {
            format!("{}… [satır kırpıldı]", l.chars().take(MAX_LINE_CHARS).collect::<String>())
        } else {
            (*l).to_string()
        };
        out.push_str(&format!("{n:>width$}\t{l}\n"));
    }
    if end < total {
        out.push_str(&format!("\n… dosyada {} satır daha var (offset={} ile devam et)\n", total - end, end + 1));
    }
    let shown = end - offset + 1;
    ToolOutput::ok(out, format!("{shown} satır okundu"))
}

/// İzin istemi için: her satırın başına işaret koyup en çok `max` satır gösterir.
pub fn preview_lines(sign: &str, text: &str, max: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = lines.iter().take(max).map(|l| format!("{sign} {l}")).collect();
    if lines.len() > max {
        out.push(format!("  … {} satır daha", lines.len() - max));
    }
    out.join("\n")
}

fn line_of(content: &str, byte_idx: usize) -> usize {
    content[..byte_idx].bytes().filter(|&b| b == b'\n').count() + 1
}

fn diff_display(start_line: usize, old: &str, new: &str) -> String {
    let mut out = String::new();
    let mut n = start_line;
    let max = 14;
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    for (i, l) in old_lines.iter().enumerate() {
        if i >= max {
            out.push_str(&format!("  … {} satır daha silindi\n", old_lines.len() - max));
            break;
        }
        out.push_str(&format!("- {n:>4} {l}\n"));
        n += 1;
    }
    n = start_line;
    for (i, l) in new_lines.iter().enumerate() {
        if i >= max {
            out.push_str(&format!("  … {} satır daha eklendi\n", new_lines.len() - max));
            break;
        }
        out.push_str(&format!("+ {n:>4} {l}\n"));
        n += 1;
    }
    out.trim_end().to_string()
}

pub fn write_file(args: &Value, ctx: &ToolCtx) -> ToolOutput {
    let Some(p) = str_arg(args, "path") else { return ToolOutput::err("path gerekli") };
    let Some(content) = str_arg(args, "content") else { return ToolOutput::err("content gerekli") };
    let path = ctx.resolve(&p);
    let existed = path.exists();
    if existed {
        if path.is_dir() {
            return ToolOutput::err("Hedef bir dizin");
        }
        if !ctx.read_files.lock().unwrap().contains(&ToolCtx::key(&path)) {
            return ToolOutput::err(format!(
                "{} zaten var ve bu oturumda okunmadı. Önce read_file ile oku (üzerine yazmadan önce içeriği görmelisin).",
                ctx.rel(&path)
            ));
        }
    }
    if let Some(parent) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            return ToolOutput::err(format!("Dizin oluşturulamadı: {e}"));
        }
    }
    let old = if existed { std::fs::read_to_string(&path).unwrap_or_default() } else { String::new() };
    if let Err(e) = std::fs::write(&path, &content) {
        return ToolOutput::err(format!("Yazılamadı: {e}"));
    }
    ctx.read_files.lock().unwrap().insert(ToolCtx::key(&path));
    let n = content.lines().count();
    if existed {
        let disp = format!("{n} satır yazıldı (güncellendi)\n{}", diff_display(1, &old, &content));
        ToolOutput::ok(format!("{} güncellendi ({n} satır).", ctx.rel(&path)), disp).with_kind(OutKind::Diff)
    } else {
        let preview: String = content.lines().take(8).enumerate().map(|(i, l)| format!("+ {:>4} {l}\n", i + 1)).collect();
        let more = if n > 8 { format!("  … {} satır daha\n", n - 8) } else { String::new() };
        ToolOutput::ok(
            format!("{} oluşturuldu ({n} satır).", ctx.rel(&path)),
            format!("{n} satırlık yeni dosya oluşturuldu\n{preview}{more}").trim_end().to_string(),
        )
        .with_kind(OutKind::Diff)
    }
}

pub fn edit_file(args: &Value, ctx: &ToolCtx) -> ToolOutput {
    let Some(p) = str_arg(args, "path") else { return ToolOutput::err("path gerekli") };
    let Some(old) = str_arg(args, "old_string") else { return ToolOutput::err("old_string gerekli") };
    let Some(new) = str_arg(args, "new_string") else { return ToolOutput::err("new_string gerekli") };
    let replace_all = bool_arg(args, "replace_all");
    let path = ctx.resolve(&p);
    if old == new {
        return ToolOutput::err("old_string ile new_string aynı; değişiklik yok");
    }
    if !path.exists() {
        if old.is_empty() {
            // boş old_string = yeni dosya oluştur
            return write_file(&serde_json::json!({"path": p, "content": new}), ctx);
        }
        return ToolOutput::err(format!("{} bulunamadı", ctx.rel(&path)));
    }
    if !ctx.read_files.lock().unwrap().contains(&ToolCtx::key(&path)) {
        return ToolOutput::err(format!("{} bu oturumda okunmadı. Düzenlemeden önce read_file ile oku.", ctx.rel(&path)));
    }
    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(e) => return ToolOutput::err(format!("Okunamadı: {e}")),
    };
    if old.is_empty() {
        return ToolOutput::err("old_string boş olamaz (var olan dosya için)");
    }
    let count = content.matches(&old).count();
    if count == 0 {
        // CRLF farkı olabilir
        return ToolOutput::err(
            "old_string dosyada bulunamadı. Girinti ve boşlukları birebir kopyaladığından emin ol; gerekirse dosyayı yeniden oku.",
        );
    }
    if count > 1 && !replace_all {
        return ToolOutput::err(format!(
            "old_string {count} yerde geçiyor. Benzersiz olması için daha fazla çevre satır ekle ya da replace_all=true ver."
        ));
    }
    let first = content.find(&old).unwrap();
    let start_line = line_of(&content, first);
    let updated = if replace_all { content.replace(&old, &new) } else { content.replacen(&old, &new, 1) };
    if let Err(e) = std::fs::write(&path, &updated) {
        return ToolOutput::err(format!("Yazılamadı: {e}"));
    }
    let added = new.lines().count();
    let removed = old.lines().count();
    let head = format!(
        "{added} satır eklendi, {removed} satır silindi{}",
        if replace_all && count > 1 { format!(" ({count} yer)") } else { String::new() }
    );
    ToolOutput::ok(
        format!("{} düzenlendi ({count} değişiklik).", ctx.rel(&path)),
        format!("{head}\n{}", diff_display(start_line, &old, &new)),
    )
    .with_kind(OutKind::Diff)
}

pub fn list_dir(args: &Value, ctx: &ToolCtx) -> ToolOutput {
    let p = str_arg(args, "path").unwrap_or_else(|| ".".into());
    let path = ctx.resolve(&p);
    let rd = match std::fs::read_dir(&path) {
        Ok(r) => r,
        Err(e) => return ToolOutput::err(format!("{} listelenemedi: {e}", ctx.rel(&path))),
    };
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let meta = e.metadata().ok();
        if meta.as_ref().map(|m| m.is_dir()).unwrap_or(false) {
            dirs.push(format!("{name}/"));
        } else {
            let size = meta.map(|m| m.len()).unwrap_or(0);
            files.push(format!("{name}  ({})", human_size(size)));
        }
    }
    dirs.sort();
    files.sort();
    let total = dirs.len() + files.len();
    let mut all: Vec<String> = dirs;
    all.extend(files);
    let mut out = all.iter().take(500).cloned().collect::<Vec<_>>().join("\n");
    if total > 500 {
        out.push_str(&format!("\n… {} girdi daha", total - 500));
    }
    if out.is_empty() {
        out = "(boş dizin)".into();
    }
    ToolOutput::ok(out, format!("{total} girdi"))
}

pub fn human_size(n: u64) -> String {
    const U: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", U[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tmp_ctx(name: &str) -> ToolCtx {
        let d = std::env::temp_dir().join(format!("sentez-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        ToolCtx::new(d)
    }

    #[test]
    fn write_read_edit_cycle() {
        let ctx = tmp_ctx("fs");
        let w = write_file(&json!({"path":"a/b.txt","content":"merhaba\ndünya\n"}), &ctx);
        assert!(!w.is_error, "{}", w.model);
        let r = read_file(&json!({"path":"a/b.txt"}), &ctx);
        assert!(r.model.contains("dünya"));
        let e = edit_file(&json!({"path":"a/b.txt","old_string":"dünya","new_string":"evren"}), &ctx);
        assert!(!e.is_error, "{}", e.model);
        let r = read_file(&json!({"path":"a/b.txt"}), &ctx);
        assert!(r.model.contains("evren"));
        let dup = edit_file(&json!({"path":"a/b.txt","old_string":"zzz","new_string":"y"}), &ctx);
        assert!(dup.is_error);
    }

    #[test]
    fn edit_requires_read() {
        let ctx = tmp_ctx("fs2");
        std::fs::write(ctx.cwd.join("x.txt"), "abc").unwrap();
        let e = edit_file(&json!({"path":"x.txt","old_string":"a","new_string":"b"}), &ctx);
        assert!(e.is_error);
    }

    #[test]
    fn ambiguous_edit() {
        let ctx = tmp_ctx("fs3");
        std::fs::write(ctx.cwd.join("x.txt"), "a a a").unwrap();
        read_file(&json!({"path":"x.txt"}), &ctx);
        let e = edit_file(&json!({"path":"x.txt","old_string":"a","new_string":"b"}), &ctx);
        assert!(e.is_error);
        let e = edit_file(&json!({"path":"x.txt","old_string":"a","new_string":"b","replace_all":true}), &ctx);
        assert!(!e.is_error);
        assert_eq!(std::fs::read_to_string(ctx.cwd.join("x.txt")).unwrap(), "b b b");
    }
}
