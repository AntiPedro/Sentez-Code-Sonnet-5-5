//! glob ve grep: `ignore` (ripgrep'in yürüyücüsü) + `regex` ile hızlı arama.

use super::{bool_arg, num_arg, str_arg, ToolCtx, ToolOutput};
use globset::{Glob, GlobMatcher};
use ignore::WalkBuilder;
use regex::RegexBuilder;
use serde_json::Value;
use std::path::Path;
use std::time::SystemTime;

fn build_matcher(pattern: &str) -> Result<GlobMatcher, String> {
    let pat = pattern.trim();
    // "*.rs" gibi eğik çizgisiz desenler her dizinde eşleşsin
    let full = if pat.contains('/') { pat.trim_start_matches("./").to_string() } else { format!("**/{pat}") };
    Glob::new(&full).map(|g| g.compile_matcher()).map_err(|e| format!("Geçersiz desen: {e}"))
}

pub fn glob(args: &Value, ctx: &ToolCtx) -> ToolOutput {
    let Some(pattern) = str_arg(args, "pattern") else { return ToolOutput::err("pattern gerekli") };
    let root = ctx.resolve(&str_arg(args, "path").unwrap_or_else(|| ".".into()));
    let matcher = match build_matcher(&pattern) {
        Ok(m) => m,
        Err(e) => return ToolOutput::err(e),
    };
    let mut hits: Vec<(SystemTime, String)> = Vec::new();
    for entry in WalkBuilder::new(&root).build().flatten() {
        let p = entry.path();
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        let rel = p.strip_prefix(&root).unwrap_or(p);
        if matcher.is_match(rel) {
            let mt = entry.metadata().ok().and_then(|m| m.modified().ok()).unwrap_or(SystemTime::UNIX_EPOCH);
            hits.push((mt, ctx.rel(p)));
        }
    }
    hits.sort_by_key(|h| std::cmp::Reverse(h.0));
    let total = hits.len();
    if total == 0 {
        return ToolOutput::ok("Eşleşen dosya yok.", "eşleşme yok");
    }
    let mut out = hits.iter().take(200).map(|h| h.1.clone()).collect::<Vec<_>>().join("\n");
    if total > 200 {
        out.push_str(&format!("\n… {} dosya daha (deseni daralt)", total - 200));
    }
    ToolOutput::ok(out, format!("{total} dosya"))
}

pub fn grep(args: &Value, ctx: &ToolCtx) -> ToolOutput {
    let Some(pattern) = str_arg(args, "pattern") else { return ToolOutput::err("pattern gerekli") };
    let root = ctx.resolve(&str_arg(args, "path").unwrap_or_else(|| ".".into()));
    let mode = str_arg(args, "output_mode").unwrap_or_else(|| "content".into());
    let context = num_arg(args, "context").unwrap_or(0) as usize;
    let limit = num_arg(args, "head_limit").unwrap_or(250).max(1) as usize;
    let re = match RegexBuilder::new(&pattern).case_insensitive(bool_arg(args, "case_insensitive")).build() {
        Ok(r) => r,
        Err(e) => return ToolOutput::err(format!("Geçersiz regex: {e}")),
    };
    let file_glob = match str_arg(args, "glob") {
        Some(g) if !g.trim().is_empty() => match build_matcher(&g) {
            Ok(m) => Some(m),
            Err(e) => return ToolOutput::err(e),
        },
        _ => None,
    };

    let mut lines_out: Vec<String> = Vec::new();
    let mut files_hit = 0usize;
    let mut total_matches = 0usize;
    let mut truncated = false;

    let walker = WalkBuilder::new(&root).build();
    'files: for entry in walker.flatten() {
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        let p = entry.path();
        if root.is_dir() {
            if let Some(g) = &file_glob {
                let rel = p.strip_prefix(&root).unwrap_or(p);
                if !g.is_match(rel) {
                    continue;
                }
            }
        }
        if entry.metadata().map(|m| m.len() > 5 * 1024 * 1024).unwrap_or(false) {
            continue;
        }
        let Ok(bytes) = std::fs::read(p) else { continue };
        if bytes.iter().take(8192).any(|&b| b == 0) {
            continue;
        }
        let text = String::from_utf8_lossy(&bytes);
        let lines: Vec<&str> = text.lines().collect();
        let matched: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| re.is_match(l)).map(|(i, _)| i).collect();
        if matched.is_empty() {
            continue;
        }
        files_hit += 1;
        total_matches += matched.len();
        let name = display_path(ctx, p);
        match mode.as_str() {
            "files_with_matches" | "files" => {
                lines_out.push(name);
                if lines_out.len() >= limit {
                    truncated = true;
                    break 'files;
                }
            }
            "count" => {
                lines_out.push(format!("{name}:{}", matched.len()));
                if lines_out.len() >= limit {
                    truncated = true;
                    break 'files;
                }
            }
            _ => {
                let mut printed_upto: isize = -1;
                for &i in &matched {
                    let from = i.saturating_sub(context).max((printed_upto + 1) as usize);
                    let to = (i + context).min(lines.len() - 1);
                    if context > 0 && printed_upto >= 0 && from as isize > printed_upto + 1 {
                        lines_out.push("--".into());
                    }
                    for (j, l) in lines.iter().enumerate().take(to + 1).skip(from) {
                        let sep = if j == i { ':' } else { '-' };
                        let l: String =
                            if l.chars().count() > 300 { l.chars().take(300).collect::<String>() + "…" } else { (*l).to_string() };
                        lines_out.push(format!("{name}{sep}{}{sep}{l}", j + 1));
                    }
                    printed_upto = to as isize;
                    if lines_out.len() >= limit {
                        truncated = true;
                        break 'files;
                    }
                }
            }
        }
    }

    if lines_out.is_empty() {
        return ToolOutput::ok("Eşleşme bulunamadı.", "eşleşme yok");
    }
    let mut out = lines_out.join("\n");
    if truncated {
        out.push_str(&format!("\n… sonuçlar {limit} satırda kesildi (deseni ya da glob'u daralt)"));
    }
    ToolOutput::ok(out, format!("{total_matches} eşleşme, {files_hit} dosya"))
}

fn display_path(ctx: &ToolCtx, p: &Path) -> String {
    ctx.rel(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn grep_and_glob() {
        let d = std::env::temp_dir().join(format!("sentez-test-search-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::write(d.join("src/a.rs"), "fn main() {\n    println!(\"selam\");\n}\n").unwrap();
        std::fs::write(d.join("src/b.txt"), "selam dünya\n").unwrap();
        let ctx = ToolCtx::new(d);
        let g = glob(&json!({"pattern":"*.rs"}), &ctx);
        assert!(g.model.contains("a.rs") && !g.model.contains("b.txt"), "{}", g.model);
        let r = grep(&json!({"pattern":"selam","glob":"*.rs"}), &ctx);
        assert!(r.model.contains("a.rs") && !r.model.contains("b.txt"), "{}", r.model);
        let c = grep(&json!({"pattern":"selam","output_mode":"count"}), &ctx);
        assert!(c.model.contains(":1"));
        let bad = grep(&json!({"pattern":"("}), &ctx);
        assert!(bad.is_error);
    }
}
