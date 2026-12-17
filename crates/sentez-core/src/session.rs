//! Oturum kaydı (--continue / /resume) ve girdi geçmişi.

use crate::api::Msg;
use crate::config::data_dir;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub cwd: String,
    pub model: String,
    pub title: String,
    pub created: u64,
    pub updated: u64,
    pub messages: Vec<Msg>,
    #[serde(default)]
    pub tokens_in: u64,
    #[serde(default)]
    pub tokens_out: u64,
}

fn dir() -> PathBuf {
    data_dir().join("sessions")
}

impl Session {
    pub fn new(cwd: &str, model: &str) -> Session {
        let now = crate::util::now_secs();
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
        Session {
            id: format!("{now}-{:04x}", nanos & 0xffff),
            cwd: cwd.to_string(),
            model: model.to_string(),
            title: String::new(),
            created: now,
            updated: now,
            messages: vec![],
            tokens_in: 0,
            tokens_out: 0,
        }
    }

    pub fn save(&mut self) {
        if self.messages.is_empty() {
            return;
        }
        self.updated = crate::util::now_secs();
        if self.title.is_empty() {
            if let Some(first) = self.messages.iter().find(|m| m.role == "user").and_then(|m| m.content.clone()) {
                self.title = crate::tools::short(&first, 70);
            }
        }
        let d = dir();
        if std::fs::create_dir_all(&d).is_err() {
            return;
        }
        if let Ok(s) = serde_json::to_string(self) {
            let tmp = d.join(format!("{}.json.tmp", self.id));
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, d.join(format!("{}.json", self.id)));
            }
        }
    }
}

/// Bu dizindeki oturumlar, en yeni önce.
pub fn list_for_cwd(cwd: &str, limit: usize) -> Vec<Session> {
    let mut out: Vec<Session> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir()) {
        for e in rd.flatten() {
            if e.path().extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            if let Ok(s) = std::fs::read_to_string(e.path()) {
                if let Ok(sess) = serde_json::from_str::<Session>(&s) {
                    if sess.cwd == cwd {
                        out.push(sess);
                    }
                }
            }
        }
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.updated));
    out.truncate(limit);
    out
}

fn history_path() -> PathBuf {
    data_dir().join("history.jsonl")
}

pub fn load_input_history() -> Vec<String> {
    let Ok(s) = std::fs::read_to_string(history_path()) else { return vec![] };
    let mut v: Vec<String> = s.lines().filter_map(|l| serde_json::from_str::<String>(l).ok()).collect();
    let n = v.len();
    if n > 500 {
        v.drain(..n - 500);
    }
    v
}

pub fn append_input_history(entry: &str) {
    use std::io::Write;
    let _ = std::fs::create_dir_all(data_dir());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(history_path()) {
        if let Ok(line) = serde_json::to_string(entry) {
            let _ = writeln!(f, "{line}");
        }
    }
}

/// Tüm oturumlar (tüm projeler), en yeni önce.
pub fn list_all(limit: usize) -> Vec<Session> {
    let mut out: Vec<Session> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir()) {
        for e in rd.flatten() {
            if e.path().extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            if let Ok(s) = std::fs::read_to_string(e.path()) {
                if let Ok(mut sess) = serde_json::from_str::<Session>(&s) {
                    sess.messages.clear(); // listede mesajlara gerek yok
                    out.push(sess);
                }
            }
        }
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.updated));
    out.truncate(limit);
    out
}

fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

pub fn load(id: &str) -> Option<Session> {
    if !safe_id(id) {
        return None;
    }
    let s = std::fs::read_to_string(dir().join(format!("{id}.json"))).ok()?;
    serde_json::from_str(&s).ok()
}

pub fn delete(id: &str) {
    if safe_id(id) {
        let _ = std::fs::remove_file(dir().join(format!("{id}.json")));
    }
}
