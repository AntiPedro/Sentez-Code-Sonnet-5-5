//! Ajan araçları: dosya okuma/yazma/düzenleme, arama, kabuk, web.

mod fs;
mod search;
mod shell;
mod web;

use crate::config::PermMode;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const MAX_MODEL_OUTPUT: usize = 30_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutKind {
    Plain,
    Diff,
    Todos,
}

#[derive(Debug, Clone)]
pub struct ToolOutput {
    /// Modele geri verilen metin.
    pub model: String,
    /// Kullanıcıya gösterilen (kısa) metin.
    pub display: String,
    pub is_error: bool,
    pub kind: OutKind,
}

impl ToolOutput {
    pub fn ok(model: impl Into<String>, display: impl Into<String>) -> Self {
        ToolOutput { model: model.into(), display: display.into(), is_error: false, kind: OutKind::Plain }
    }
    pub fn err(msg: impl Into<String>) -> Self {
        let m = msg.into();
        ToolOutput { model: m.clone(), display: m, is_error: true, kind: OutKind::Plain }
    }
    pub fn with_kind(mut self, k: OutKind) -> Self {
        self.kind = k;
        self
    }
}

#[derive(Debug, Clone)]
pub struct Todo {
    pub content: String,
    pub status: String, // pending | in_progress | completed
}

#[derive(Clone)]
pub struct ToolCtx {
    pub cwd: PathBuf,
    pub http: reqwest::Client,
    pub read_files: Arc<Mutex<HashSet<PathBuf>>>,
    pub todos: Arc<Mutex<Vec<Todo>>>,
}

impl ToolCtx {
    pub fn new(cwd: PathBuf) -> Self {
        ToolCtx {
            cwd,
            http: crate::api::http_client(),
            read_files: Arc::new(Mutex::new(HashSet::new())),
            todos: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn resolve(&self, p: &str) -> PathBuf {
        let p = p.trim();
        let expanded = if let Some(rest) = p.strip_prefix("~/") {
            dirs::home_dir().map(|h| h.join(rest)).unwrap_or_else(|| PathBuf::from(p))
        } else {
            PathBuf::from(p)
        };
        if expanded.is_absolute() {
            expanded
        } else {
            self.cwd.join(expanded)
        }
    }

    pub fn key(path: &Path) -> PathBuf {
        std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    }

    /// Yola göre (varsa) cwd'ye göreli gösterim.
    pub fn rel(&self, p: &Path) -> String {
        p.strip_prefix(&self.cwd).unwrap_or(p).display().to_string()
    }
}

pub fn str_arg(args: &Value, key: &str) -> Option<String> {
    args.get(key).and_then(|v| match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    })
}

pub fn num_arg(args: &Value, key: &str) -> Option<u64> {
    args.get(key).and_then(|v| match v {
        Value::Number(n) => n.as_u64().or_else(|| n.as_f64().map(|f| f.max(0.0) as u64)),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    })
}

pub fn bool_arg(args: &Value, key: &str) -> bool {
    match args.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s == "true",
        _ => false,
    }
}

/// Uzun metni ortasından kırpar (baş + son korunur).
pub fn truncate_middle(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        return s.to_string();
    }
    let head: String = s.chars().take(max * 2 / 3).collect();
    let tail: String = s.chars().skip(n - max / 3).collect();
    format!("{head}\n\n… [{} karakter kırpıldı] …\n\n{tail}", n - max * 2 / 3 - max / 3)
}

pub fn definitions() -> Value {
    fn f(name: &str, desc: &str, props: Value, req: &[&str]) -> Value {
        json!({
            "type": "function",
            "function": {
                "name": name,
                "description": desc,
                "parameters": { "type": "object", "properties": props, "required": req }
            }
        })
    }
    json!([
        f("read_file",
          "Bir dosyayı okur. Satır numaralarıyla (cat -n biçimi) döner. Büyük dosyalarda offset/limit kullan. Bir dosyayı düzenlemeden önce mutlaka oku.",
          json!({
            "path": {"type":"string","description":"Dosya yolu (çalışma dizinine göre ya da mutlak)"},
            "offset": {"type":"integer","description":"Başlangıç satırı (1'den başlar)"},
            "limit": {"type":"integer","description":"Okunacak en fazla satır (varsayılan 2000)"}
          }), &["path"]),
        f("write_file",
          "Dosyayı oluşturur ya da tamamen üzerine yazar. Var olan bir dosyayı yazmadan önce read_file ile okumuş olmalısın. Küçük değişiklikler için edit_file tercih et.",
          json!({
            "path": {"type":"string"},
            "content": {"type":"string","description":"Dosyanın tam içeriği"}
          }), &["path","content"]),
        f("edit_file",
          "Dosyada tam metin eşleşmesiyle değiştirme yapar. old_string dosyada TEK kez geçmeli (aksi halde daha fazla bağlam ekle ya da replace_all kullan). Girintiyi birebir koru.",
          json!({
            "path": {"type":"string"},
            "old_string": {"type":"string","description":"Değiştirilecek tam metin"},
            "new_string": {"type":"string","description":"Yerine gelecek metin"},
            "replace_all": {"type":"boolean","description":"Tüm eşleşmeleri değiştir"}
          }), &["path","old_string","new_string"]),
        f("list_dir",
          "Bir dizinin içeriğini listeler (dizinler önce).",
          json!({"path": {"type":"string","description":"Dizin (varsayılan: çalışma dizini)"}}), &[]),
        f("glob",
          "Dosya adı desenine göre dosya bulur (ör. \"**/*.rs\", \"src/**/*.tsx\"). .gitignore'a uyar, en yeni değişen önce gelir.",
          json!({
            "pattern": {"type":"string"},
            "path": {"type":"string","description":"Aranacak dizin (varsayılan: çalışma dizini)"}
          }), &["pattern"]),
        f("grep",
          "Dosya içeriğinde düzenli ifade (regex) arar. Hızlıdır, .gitignore'a uyar.",
          json!({
            "pattern": {"type":"string","description":"Rust regex sözdizimi"},
            "path": {"type":"string","description":"Dosya ya da dizin"},
            "glob": {"type":"string","description":"Dosya filtresi, ör. \"*.rs\""},
            "output_mode": {"type":"string","enum":["content","files_with_matches","count"],"description":"Varsayılan: content"},
            "context": {"type":"integer","description":"Eşleşme çevresindeki satır sayısı"},
            "case_insensitive": {"type":"boolean"},
            "head_limit": {"type":"integer","description":"En fazla sonuç (varsayılan 250)"}
          }), &["pattern"]),
        f("bash",
          "Kabukta komut çalıştırır (çalışma dizininde). stdout+stderr ve çıkış kodu döner. Etkileşimli komut çalıştırma. Uzun işler için timeout_secs ver (en çok 600).",
          json!({
            "command": {"type":"string"},
            "description": {"type":"string","description":"Komutun ne yaptığına dair 5-10 kelimelik açıklama"},
            "timeout_secs": {"type":"integer","description":"Varsayılan 120"}
          }), &["command"]),
        f("web_fetch",
          "Bir web sayfasını ya da API uç noktasını GET ile çeker; HTML metne çevrilir.",
          json!({
            "url": {"type":"string"},
            "max_chars": {"type":"integer","description":"Varsayılan 12000"}
          }), &["url"]),
        f("web_search",
          "Web'de arama yapar; başlık, bağlantı ve özet döner.",
          json!({"query": {"type":"string"}}), &["query"]),
        f("todo_write",
          "Çok adımlı işlerde görev listesini yazar/günceller. Her çağrıda listenin tamamını gönder. status: pending | in_progress | completed. Aynı anda yalnızca bir görev in_progress olsun.",
          json!({
            "todos": {"type":"array","items":{"type":"object","properties":{
              "content":{"type":"string"},
              "status":{"type":"string","enum":["pending","in_progress","completed"]}
            },"required":["content","status"]}}
          }), &["todos"])
    ])
}

/// Aracın nasıl onaylanacağı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Perm {
    Allow,
    Ask,
    Deny(String),
}

pub fn is_read_only_tool(name: &str) -> bool {
    matches!(name, "read_file" | "list_dir" | "glob" | "grep" | "web_search" | "todo_write")
}

pub fn permission(name: &str, args: &Value, mode: PermMode) -> Perm {
    if is_read_only_tool(name) {
        return Perm::Allow;
    }
    match name {
        "write_file" | "edit_file" => match mode {
            PermMode::Plan => Perm::Deny(
                "Plan modundasın: dosya değiştirilemez. Önce planı sun; kullanıcı onaylayınca (Shift+Tab ile mod değişir) uygula.".into(),
            ),
            PermMode::AutoEdit | PermMode::Yolo => Perm::Allow,
            PermMode::Ask => Perm::Ask,
        },
        "bash" => {
            let cmd = str_arg(args, "command").unwrap_or_default();
            let safe = shell::is_safe_command(&cmd);
            match mode {
                PermMode::Yolo => Perm::Allow,
                _ if safe => Perm::Allow,
                PermMode::Plan => Perm::Deny("Plan modundasın: yalnızca salt okunur komutlar çalıştırılabilir.".into()),
                _ => Perm::Ask,
            }
        }
        "web_fetch" => match mode {
            PermMode::Yolo => Perm::Allow,
            _ => Perm::Ask,
        },
        _ => Perm::Ask,
    }
}

/// "Bu oturumda hep izin ver" anahtarı.
pub fn perm_key(name: &str, args: &Value) -> String {
    if name == "bash" {
        let cmd = str_arg(args, "command").unwrap_or_default();
        let mut it = cmd.split_whitespace();
        let first = it.next().unwrap_or("");
        let second = it.next().unwrap_or("");
        if !second.starts_with('-')
            && !second.is_empty()
            && matches!(
                first,
                "git" | "cargo" | "npm" | "npx" | "pnpm" | "yarn" | "go" | "make" | "docker" | "pip" | "python" | "python3" | "node"
            )
        {
            return format!("bash:{first} {second}");
        }
        return format!("bash:{first}");
    }
    if name == "web_fetch" {
        if let Some(u) = str_arg(args, "url") {
            let host = u.split("://").nth(1).unwrap_or(&u).split('/').next().unwrap_or("").to_string();
            return format!("web_fetch:{host}");
        }
    }
    name.to_string()
}

pub fn short(s: &str, max: usize) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > max {
        one.chars().take(max.saturating_sub(1)).collect::<String>() + "…"
    } else {
        one
    }
}

/// Kullanıcıya gösterilen tek satırlık başlık, ör. `Oku(src/main.rs)`.
pub fn title(name: &str, args: &Value, cwd: &Path) -> String {
    let rel = |k: &str| -> String {
        let p = str_arg(args, k).unwrap_or_default();
        let pb = PathBuf::from(&p);
        pb.strip_prefix(cwd).map(|x| x.display().to_string()).unwrap_or(p)
    };
    match name {
        "read_file" => format!("Oku({})", rel("path")),
        "write_file" => format!("Yaz({})", rel("path")),
        "edit_file" => format!("Düzenle({})", rel("path")),
        "list_dir" => format!("Listele({})", {
            let p = rel("path");
            if p.is_empty() {
                ".".into()
            } else {
                p
            }
        }),
        "glob" => format!("Glob({})", str_arg(args, "pattern").unwrap_or_default()),
        "grep" => format!("Ara({})", short(&str_arg(args, "pattern").unwrap_or_default(), 60)),
        "bash" => format!("Bash({})", short(&str_arg(args, "command").unwrap_or_default(), 90)),
        "web_fetch" => format!("WebÇek({})", short(&str_arg(args, "url").unwrap_or_default(), 80)),
        "web_search" => format!("WebAra({})", short(&str_arg(args, "query").unwrap_or_default(), 70)),
        "todo_write" => "Görevler".to_string(),
        other => format!("{other}(…)"),
    }
}

/// İzin isteminde gösterilen ayrıntı (komut, yol, diff önizlemesi).
pub fn permission_detail(name: &str, args: &Value) -> String {
    match name {
        "bash" => str_arg(args, "command").unwrap_or_default(),
        "write_file" => {
            let c = str_arg(args, "content").unwrap_or_default();
            format!("{} ({} satır)\n{}", str_arg(args, "path").unwrap_or_default(), c.lines().count(), fs::preview_lines("+", &c, 10))
        }
        "edit_file" => {
            let old = str_arg(args, "old_string").unwrap_or_default();
            let new = str_arg(args, "new_string").unwrap_or_default();
            format!(
                "{}\n{}\n{}",
                str_arg(args, "path").unwrap_or_default(),
                fs::preview_lines("-", &old, 8),
                fs::preview_lines("+", &new, 8)
            )
        }
        "web_fetch" => str_arg(args, "url").unwrap_or_default(),
        _ => String::new(),
    }
}

pub async fn execute(name: &str, args: &Value, ctx: &ToolCtx) -> ToolOutput {
    match name {
        "read_file" => fs::read_file(args, ctx),
        "write_file" => fs::write_file(args, ctx),
        "edit_file" => fs::edit_file(args, ctx),
        "list_dir" => fs::list_dir(args, ctx),
        "glob" => search::glob(args, ctx),
        "grep" => search::grep(args, ctx),
        "bash" => shell::bash(args, ctx).await,
        "web_fetch" => web::fetch(args, ctx).await,
        "web_search" => web::search(args, ctx).await,
        "todo_write" => todo_write(args, ctx),
        other => ToolOutput::err(format!("Bilinmeyen araç: {other}")),
    }
}

fn todo_write(args: &Value, ctx: &ToolCtx) -> ToolOutput {
    let Some(arr) = args.get("todos").and_then(|v| v.as_array()) else {
        return ToolOutput::err("todos dizisi gerekli");
    };
    let list: Vec<Todo> = arr
        .iter()
        .filter_map(|t| {
            let content = str_arg(t, "content")?;
            let status = str_arg(t, "status").unwrap_or_else(|| "pending".into());
            Some(Todo { content, status })
        })
        .collect();
    let mut shown = String::new();
    for t in &list {
        let mark = match t.status.as_str() {
            "completed" => "[x]",
            "in_progress" => "[~]",
            _ => "[ ]",
        };
        shown.push_str(&format!("{mark} {}\n", t.content));
    }
    *ctx.todos.lock().unwrap() = list;
    ToolOutput::ok("Görev listesi güncellendi. Devam et.", shown.trim_end()).with_kind(OutKind::Todos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn middle_truncate() {
        let s = "a".repeat(1000);
        let t = truncate_middle(&s, 100);
        assert!(t.contains("kırpıldı"));
        assert!(t.len() < 400);
    }

    #[test]
    fn perms() {
        let a = json!({"command":"ls -la"});
        assert_eq!(permission("bash", &a, PermMode::Ask), Perm::Allow);
        let a = json!({"command":"rm -rf x"});
        assert_eq!(permission("bash", &a, PermMode::Ask), Perm::Ask);
        assert_eq!(permission("bash", &a, PermMode::Yolo), Perm::Allow);
        assert!(matches!(permission("bash", &a, PermMode::Plan), Perm::Deny(_)));
        assert_eq!(permission("edit_file", &json!({}), PermMode::AutoEdit), Perm::Allow);
        assert_eq!(permission("read_file", &json!({}), PermMode::Plan), Perm::Allow);
    }

    #[test]
    fn keys() {
        assert_eq!(perm_key("bash", &json!({"command":"cargo build --release"})), "bash:cargo build");
        assert_eq!(perm_key("bash", &json!({"command":"make"})), "bash:make");
    }

    #[test]
    fn defs_valid() {
        let d = definitions();
        assert!(d.as_array().unwrap().len() >= 10);
    }
}
