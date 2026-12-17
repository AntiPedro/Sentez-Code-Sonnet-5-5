//! Masaüstü uygulaması için oturum motoru.
//!
//! Arayüz katmanı (Tauri) yalnızca bu motoru çağırır ve `Emit` geri çağrısıyla gelen
//! JSON olaylarını ön yüze iletir. Böylece tüm iş mantığı arayüzden bağımsız, test edilebilir kalır.
//!
//! Ön yüze giden olaylar (`sid` her zaman oturum kimliğidir):
//! `text`, `reasoning`, `tool_start`, `permission`, `tool_result`, `usage`, `notice`, `error`, `idle`.

use crate::agent::{self, AgentEvent, AgentParams, Decision, Shared};
use crate::api::Msg;
use crate::config::{self, Config, PermMode, MODELS};
use crate::session::{self, Session};
use crate::tools::{self, OutKind, ToolCtx};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

pub type Emit = Arc<dyn Fn(Value) + Send + Sync + 'static>;

struct Runtime {
    session: Session,
    ctx: ToolCtx,
    shared: Arc<Shared>,
    handles: Vec<JoinHandle<()>>,
    running: bool,
}

struct Inner {
    cfg: Config,
    rts: HashMap<String, Runtime>,
    perms: HashMap<String, oneshot::Sender<Decision>>,
}

#[derive(Clone)]
pub struct Engine {
    emit: Emit,
    inner: Arc<Mutex<Inner>>,
}

fn make_runtime(cfg: &Config, session: Session) -> Runtime {
    let cwd = PathBuf::from(&session.cwd);
    Runtime { ctx: ToolCtx::new(cwd), shared: Shared::new(cfg.perm_mode), handles: vec![], running: false, session }
}

fn info(rt: &Runtime) -> Value {
    json!({
        "id": rt.session.id,
        "title": rt.session.title,
        "cwd": rt.session.cwd,
        "model": rt.session.model,
        "updated": rt.session.updated,
        "running": rt.running,
        "tokensIn": rt.session.tokens_in,
        "tokensOut": rt.session.tokens_out,
    })
}

fn session_info(s: &Session) -> Value {
    json!({ "id": s.id, "title": s.title, "cwd": s.cwd, "model": s.model, "updated": s.updated, "running": false,
            "tokensIn": s.tokens_in, "tokensOut": s.tokens_out })
}

/// Kayıtlı mesaj geçmişini ön yüzün gösterdiği bloklara çevirir.
pub fn blocks_from_messages(msgs: &[Msg], cwd: &Path) -> Vec<Value> {
    let mut blocks: Vec<Value> = Vec::new();
    for m in msgs {
        match m.role.as_str() {
            "user" => blocks.push(json!({ "k": "user", "text": m.content.clone().unwrap_or_default() })),
            "assistant" => {
                if let Some(t) = m.content.as_ref().filter(|t| !t.trim().is_empty()) {
                    blocks.push(json!({ "k": "text", "text": t }));
                }
                for c in m.tool_calls.iter().flatten() {
                    let args: Value = serde_json::from_str(&c.function.arguments).unwrap_or(Value::Null);
                    blocks.push(json!({
                        "k": "tool", "id": c.id, "name": c.function.name,
                        "title": tools::title(&c.function.name, &args, cwd),
                        "output": "", "isError": false, "status": "done", "kind": "plain",
                    }));
                }
            }
            "tool" => {
                let id = m.tool_call_id.clone().unwrap_or_default();
                let content = m.content.clone().unwrap_or_default();
                if let Some(b) = blocks.iter_mut().rev().find(|b| b["k"] == "tool" && b["id"] == id.as_str()) {
                    b["isError"] = json!(content.starts_with("Hata"));
                    b["output"] = json!(tools::short(&content, 3000));
                }
            }
            _ => {}
        }
    }
    blocks
}

impl Engine {
    pub fn new(emit: Emit) -> Engine {
        Engine { emit, inner: Arc::new(Mutex::new(Inner { cfg: Config::load(), rts: HashMap::new(), perms: HashMap::new() })) }
    }

    fn emit(&self, v: Value) {
        (self.emit)(v);
    }

    // ───────────── yapılandırma ─────────────

    pub fn config(&self) -> Value {
        let g = self.inner.lock().unwrap();
        let mut v = serde_json::to_value(&g.cfg).unwrap_or(Value::Null);
        v["hasKey"] = json!(!g.cfg.api_key().is_empty());
        v["version"] = json!(config::VERSION);
        v
    }

    pub fn set_config(&self, v: Value) -> Result<Value, String> {
        let cfg: Config = serde_json::from_value(v).map_err(|e| format!("Geçersiz ayar: {e}"))?;
        {
            let mut g = self.inner.lock().unwrap();
            for rt in g.rts.values() {
                *rt.shared.mode.lock().unwrap() = cfg.perm_mode;
            }
            g.cfg = cfg;
            g.cfg.save().map_err(|e| format!("Ayarlar kaydedilemedi: {e}"))?;
        }
        Ok(self.config())
    }

    pub fn set_mode(&self, mode: &str) -> Result<(), String> {
        let m = PermMode::parse(mode).ok_or("Bilinmeyen izin modu")?;
        let mut g = self.inner.lock().unwrap();
        g.cfg.perm_mode = m;
        for rt in g.rts.values() {
            *rt.shared.mode.lock().unwrap() = m;
        }
        let _ = g.cfg.save();
        Ok(())
    }

    pub fn models() -> Value {
        Value::Array(
            MODELS
                .iter()
                .map(|m| json!({ "id": m.id, "name": config::pretty_name(m.id), "series": m.series, "desc": m.desc, "thinks": m.thinks, "nim": m.nim }))
                .collect(),
        )
    }

    // ───────────── oturumlar ─────────────

    pub fn new_session(&self, cwd: &str) -> Result<Value, String> {
        let dir = PathBuf::from(cwd);
        if !dir.is_dir() {
            return Err(format!("Klasör bulunamadı: {cwd}"));
        }
        let mut g = self.inner.lock().unwrap();
        let s = Session::new(cwd, &g.cfg.model);
        let rt = make_runtime(&g.cfg, s);
        let v = info(&rt);
        g.rts.insert(rt.session.id.clone(), rt);
        Ok(v)
    }

    pub fn sessions(&self) -> Vec<Value> {
        let live: HashMap<String, bool> = self.inner.lock().unwrap().rts.iter().map(|(k, r)| (k.clone(), r.running)).collect();
        session::list_all(200)
            .iter()
            .map(|s| {
                let mut v = session_info(s);
                v["running"] = json!(live.get(&s.id).copied().unwrap_or(false));
                v
            })
            .collect()
    }

    pub fn open_session(&self, id: &str) -> Result<Value, String> {
        let mut g = self.inner.lock().unwrap();
        if !g.rts.contains_key(id) {
            let s = session::load(id).ok_or("Oturum bulunamadı")?;
            let rt = make_runtime(&g.cfg, s);
            g.rts.insert(id.to_string(), rt);
        }
        let rt = &g.rts[id];
        Ok(json!({ "info": info(rt), "blocks": blocks_from_messages(&rt.session.messages, &rt.ctx.cwd), "running": rt.running }))
    }

    pub fn delete_session(&self, id: &str) {
        let _ = self.stop(id);
        self.inner.lock().unwrap().rts.remove(id);
        session::delete(id);
    }

    pub fn rename_session(&self, id: &str, title: &str) {
        let mut g = self.inner.lock().unwrap();
        if let Some(rt) = g.rts.get_mut(id) {
            rt.session.title = title.trim().chars().take(80).collect();
            rt.session.save();
        }
    }

    pub fn set_cwd(&self, id: &str, cwd: &str) -> Result<Value, String> {
        let dir = PathBuf::from(cwd);
        if !dir.is_dir() {
            return Err(format!("Klasör bulunamadı: {cwd}"));
        }
        let mut g = self.inner.lock().unwrap();
        let rt = g.rts.get_mut(id).ok_or("Oturum bulunamadı")?;
        if rt.running {
            return Err("Ajan çalışırken klasör değiştirilemez".into());
        }
        rt.session.cwd = cwd.to_string();
        rt.ctx = ToolCtx::new(dir);
        rt.session.save();
        Ok(info(rt))
    }

    // ───────────── ajan çalıştırma ─────────────

    pub fn send(&self, id: &str, text: String) -> Result<(), String> {
        let text = text.trim().to_string();
        if text.is_empty() {
            return Err("Boş mesaj".into());
        }
        let params = {
            let mut g = self.inner.lock().unwrap();
            let cfg = g.cfg.clone();
            let rt = g.rts.get_mut(id).ok_or("Oturum bulunamadı")?;
            if rt.running {
                return Err("Ajan zaten çalışıyor".into());
            }
            agent::repair_history(&mut rt.session.messages);
            rt.session.messages.push(Msg::user(text));
            rt.session.model = cfg.model.clone();
            rt.session.save();
            rt.running = true;
            AgentParams { cfg, history: rt.session.messages.clone(), ctx: rt.ctx.clone(), shared: rt.shared.clone(), use_tools: true }
        };

        let (tx, mut rx) = mpsc::unbounded_channel::<AgentEvent>();
        let h1 = tokio::spawn(agent::run(params, tx));
        let eng = self.clone();
        let sid = id.to_string();
        let h2 = tokio::spawn(async move {
            while let Some(ev) = rx.recv().await {
                eng.handle_event(&sid, ev);
            }
            eng.finish(&sid);
        });
        if let Some(rt) = self.inner.lock().unwrap().rts.get_mut(id) {
            rt.handles = vec![h1, h2];
        }
        Ok(())
    }

    fn handle_event(&self, sid: &str, ev: AgentEvent) {
        match ev {
            AgentEvent::Text(t) => self.emit(json!({ "sid": sid, "type": "text", "delta": t })),
            AgentEvent::Reasoning(t) => self.emit(json!({ "sid": sid, "type": "reasoning", "delta": t })),
            AgentEvent::Message(m) => {
                if let Some(rt) = self.inner.lock().unwrap().rts.get_mut(sid) {
                    rt.session.messages.push(m);
                    rt.session.save();
                }
            }
            AgentEvent::ToolStart { id, name, title, args } => {
                self.emit(json!({ "sid": sid, "type": "tool_start", "id": id, "name": name, "title": title, "args": args }));
            }
            AgentEvent::Permission { id, name, title, detail, key, reply } => {
                self.inner.lock().unwrap().perms.insert(format!("{sid}:{id}"), reply);
                self.emit(
                    json!({ "sid": sid, "type": "permission", "id": id, "name": name, "title": title, "detail": detail, "key": key }),
                );
            }
            AgentEvent::ToolResult { id, output } => {
                let kind = match output.kind {
                    OutKind::Plain => "plain",
                    OutKind::Diff => "diff",
                    OutKind::Todos => "todos",
                };
                let todos = if output.kind == OutKind::Todos {
                    let g = self.inner.lock().unwrap();
                    g.rts
                        .get(sid)
                        .map(|rt| {
                            rt.ctx
                                .todos
                                .lock()
                                .unwrap()
                                .iter()
                                .map(|t| json!({ "content": t.content, "status": t.status }))
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default()
                } else {
                    vec![]
                };
                self.emit(json!({
                    "sid": sid, "type": "tool_result", "id": id, "output": tools::truncate_middle(&output.display, 12_000),
                    "isError": output.is_error, "kind": kind, "todos": todos,
                }));
            }
            AgentEvent::Usage(u) => {
                let (tin, tout) = {
                    let mut g = self.inner.lock().unwrap();
                    match g.rts.get_mut(sid) {
                        Some(rt) => {
                            rt.session.tokens_in += u.prompt;
                            rt.session.tokens_out += u.completion;
                            (rt.session.tokens_in, rt.session.tokens_out)
                        }
                        None => (0, 0),
                    }
                };
                self.emit(json!({ "sid": sid, "type": "usage", "prompt": u.prompt, "completion": u.completion, "tokensIn": tin, "tokensOut": tout }));
            }
            AgentEvent::Notice(s) => self.emit(json!({ "sid": sid, "type": "notice", "text": s })),
            AgentEvent::Error(e) => self.emit(json!({ "sid": sid, "type": "error", "message": e })),
            AgentEvent::Done => {}
        }
    }

    /// Ajan bittiğinde (başarıyla ya da hatayla) çağrılır.
    fn finish(&self, sid: &str) {
        {
            let mut g = self.inner.lock().unwrap();
            let prefix = format!("{sid}:");
            g.perms.retain(|k, _| !k.starts_with(&prefix));
            if let Some(rt) = g.rts.get_mut(sid) {
                rt.running = false;
                rt.handles.clear();
                agent::repair_history(&mut rt.session.messages);
                rt.session.save();
            }
        }
        let list = self.sessions();
        self.emit(json!({ "sid": sid, "type": "idle", "sessions": list }));
    }

    pub fn stop(&self, id: &str) -> bool {
        let was_running = {
            let mut g = self.inner.lock().unwrap();
            let prefix = format!("{id}:");
            g.perms.retain(|k, _| !k.starts_with(&prefix));
            match g.rts.get_mut(id) {
                Some(rt) if rt.running => {
                    for h in rt.handles.drain(..) {
                        h.abort();
                    }
                    true
                }
                _ => false,
            }
        };
        if was_running {
            self.emit(json!({ "sid": id, "type": "notice", "text": "Durduruldu." }));
            self.finish(id);
        }
        was_running
    }

    pub fn reply_permission(&self, sid: &str, id: &str, decision: &str) -> Result<(), String> {
        let d = match decision {
            "yes" => Decision::Yes,
            "always" => Decision::Always,
            _ => Decision::No,
        };
        let tx = self.inner.lock().unwrap().perms.remove(&format!("{sid}:{id}"));
        match tx {
            Some(tx) => {
                let _ = tx.send(d);
                Ok(())
            }
            None => Err("İzin isteği bulunamadı".into()),
        }
    }
}

// ───────────── dosya sistemi yardımcıları (sağ panel) ─────────────

const HIDDEN_DIRS: &[&str] = &[".git", "node_modules", "target", ".DS_Store", "__pycache__", ".venv"];

pub fn list_dir(path: &str) -> Result<Value, String> {
    let rd = std::fs::read_dir(path).map_err(|e| format!("Klasör okunamadı: {e}"))?;
    let mut items: Vec<(bool, String, String)> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if HIDDEN_DIRS.contains(&name.as_str()) {
                return None;
            }
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            Some((is_dir, name, e.path().display().to_string()))
        })
        .collect();
    items.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase())));
    Ok(Value::Array(items.into_iter().take(1500).map(|(d, n, p)| json!({ "name": n, "path": p, "isDir": d })).collect()))
}

pub fn read_text(path: &str) -> Result<Value, String> {
    const MAX: usize = 400_000;
    let bytes = std::fs::read(path).map_err(|e| format!("Dosya okunamadı: {e}"))?;
    if bytes.iter().take(8000).any(|&b| b == 0) {
        return Ok(json!({ "binary": true, "content": "", "truncated": false, "size": bytes.len() }));
    }
    let truncated = bytes.len() > MAX;
    let slice = if truncated { &bytes[..MAX] } else { &bytes[..] };
    Ok(json!({ "binary": false, "content": String::from_utf8_lossy(slice), "truncated": truncated, "size": bytes.len() }))
}

pub fn home_dir() -> String {
    dirs::home_dir().map(|p| p.display().to_string()).unwrap_or_else(|| ".".into())
}

fn git(cwd: &str, args: &[&str]) -> Option<String> {
    let mut c = std::process::Command::new("git");
    c.args(args).current_dir(cwd);
    crate::util::hide_window(&mut c);
    let o = c.output().ok()?;
    if !o.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&o.stdout).to_string())
}

/// Git dalı ve değişen dosyalar (git deposu değilse `null`).
pub fn git_status(cwd: &str) -> Value {
    let Some(branch) = git(cwd, &["rev-parse", "--abbrev-ref", "HEAD"]) else { return Value::Null };
    let files: Vec<Value> = git(cwd, &["status", "--porcelain"])
        .unwrap_or_default()
        .lines()
        .filter(|l| l.len() > 3)
        .take(300)
        .map(|l| json!({ "status": l[..2].trim(), "path": l[3..].trim().trim_matches('"') }))
        .collect();
    json!({ "branch": branch.trim(), "files": files })
}

pub fn git_diff(cwd: &str, path: &str) -> String {
    let d = git(cwd, &["diff", "HEAD", "--", path]).unwrap_or_default();
    if d.trim().is_empty() {
        // izlenmeyen (yeni) dosya: tamamını ekleme olarak göster
        let p = Path::new(cwd).join(path);
        return std::fs::read_to_string(p)
            .map(|s| s.lines().take(2000).map(|l| format!("+{l}")).collect::<Vec<_>>().join("\n"))
            .unwrap_or_default();
    }
    d.chars().take(200_000).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{FnCall, ToolCall};

    #[test]
    fn blocks_roundtrip() {
        let call = ToolCall {
            id: "c1".into(),
            kind: "function".into(),
            function: FnCall { name: "read_file".into(), arguments: "{\"path\":\"a.rs\"}".into() },
        };
        let msgs = vec![Msg::user("selam"), Msg::assistant("bakıyorum".into(), vec![call]), Msg::tool("c1", "Hata: yok".into())];
        let b = blocks_from_messages(&msgs, Path::new("/tmp"));
        assert_eq!(b.len(), 3);
        assert_eq!(b[2]["isError"], json!(true));
        assert_eq!(b[2]["title"], json!("Oku(a.rs)"));
    }

    #[test]
    fn fs_helpers() {
        let d = std::env::temp_dir().join("sentez-engine-test");
        let _ = std::fs::create_dir_all(&d);
        std::fs::write(d.join("a.txt"), "merhaba").unwrap();
        let l = list_dir(&d.display().to_string()).unwrap();
        assert!(l.as_array().unwrap().iter().any(|e| e["name"] == "a.txt"));
        let r = read_text(&d.join("a.txt").display().to_string()).unwrap();
        assert_eq!(r["content"], json!("merhaba"));
    }
}
