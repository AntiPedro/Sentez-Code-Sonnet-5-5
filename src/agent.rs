//! Ajan döngüsü: model → araç çağrıları → izin → çalıştırma → model …

use crate::api::{stream_chat, ChatRequest, Delta, Msg, Usage};
use crate::config::{model_thinks, Config, PermMode, Provider};
use crate::prompt::build_system_prompt;
use crate::tools::{self, Perm, ToolCtx, ToolOutput};
use serde_json::Value;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use tokio::sync::{mpsc::UnboundedSender, oneshot};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Yes,
    Always,
    No,
}

pub enum AgentEvent {
    Text(String),
    Reasoning(String),
    /// Yeni bir mesaj geçmişe eklendi (asistan / araç sonucu).
    Message(Msg),
    #[allow(dead_code)]
    ToolStart {
        id: String,
        name: String,
        title: String,
        args: Value,
    },
    #[allow(dead_code)]
    Permission {
        id: String,
        name: String,
        title: String,
        detail: String,
        key: String,
        reply: oneshot::Sender<Decision>,
    },
    ToolResult {
        id: String,
        output: ToolOutput,
    },
    Usage(Usage),
    Notice(String),
    Done,
    Error(String),
}

pub struct Shared {
    pub mode: Mutex<PermMode>,
    pub allowed: Mutex<HashSet<String>>,
}

impl Shared {
    pub fn new(mode: PermMode) -> Arc<Shared> {
        Arc::new(Shared { mode: Mutex::new(mode), allowed: Mutex::new(HashSet::new()) })
    }
    pub fn mode(&self) -> PermMode {
        *self.mode.lock().unwrap()
    }
}

pub struct AgentParams {
    pub cfg: Config,
    pub history: Vec<Msg>,
    pub ctx: ToolCtx,
    pub shared: Arc<Shared>,
    /// false ise araç gönderilmez (ör. /compact).
    pub use_tools: bool,
}

/// Eski araç çıktılarını kırparak bağlamı küçük tutar (yalnızca istek kopyasında).
fn shrink_old_tool_outputs(msgs: &mut [Msg]) {
    const BUDGET_CHARS: usize = 480_000;
    let total: usize = msgs.iter().map(|m| m.content.as_ref().map(|c| c.len()).unwrap_or(0)).sum();
    if total <= BUDGET_CHARS {
        return;
    }
    let keep_from = msgs.len().saturating_sub(12);
    for m in msgs.iter_mut().take(keep_from) {
        if m.role == "tool" {
            if let Some(c) = &m.content {
                if c.len() > 600 {
                    let head: String = c.chars().take(400).collect();
                    m.content = Some(format!("{head}\n… [bağlamı küçük tutmak için eski araç çıktısı kırpıldı]"));
                }
            }
        }
    }
}

pub fn estimate_tokens(msgs: &[Msg]) -> u64 {
    let chars: usize = msgs
        .iter()
        .map(|m| {
            m.content.as_ref().map(|c| c.chars().count()).unwrap_or(0)
                + m.tool_calls.as_ref().map(|t| t.iter().map(|c| c.function.arguments.len() + c.function.name.len()).sum()).unwrap_or(0)
        })
        .sum();
    (chars / 4) as u64
}

pub async fn run(p: AgentParams, tx: UnboundedSender<AgentEvent>) {
    let AgentParams { cfg, history, ctx, shared, use_tools } = p;
    let client = ctx.http.clone();
    let key = cfg.api_key();
    if key.is_empty() {
        let _ = tx.send(AgentEvent::Error(format!(
            "{} için API anahtarı yok. `/key <anahtar>` ile ayarla ya da {} ortam değişkenini tanımla.",
            cfg.provider.label(),
            if cfg.provider == Provider::Nvidia { "NVIDIA_API_KEY" } else { "SENTEZ_API_KEY" }
        )));
        return;
    }
    let base = cfg.base_url();
    let model = cfg.real_model();
    let tool_defs = if use_tools { tools::definitions() } else { Value::Array(vec![]) };
    let effort = if cfg.provider == Provider::Sentez && model_thinks(&cfg.model) { Some(cfg.effort.api()) } else { None };

    let mut msgs: Vec<Msg> = Vec::with_capacity(history.len() + 1);
    msgs.push(Msg::system(build_system_prompt(&cfg, &ctx.cwd, shared.mode())));
    msgs.extend(history);

    for _step in 0..cfg.max_steps.max(1) {
        // mod değişmiş olabilir → sistem istemini tazele
        msgs[0] = Msg::system(build_system_prompt(&cfg, &ctx.cwd, shared.mode()));
        let mut req_msgs = msgs.clone();
        shrink_old_tool_outputs(&mut req_msgs);

        let txc = tx.clone();
        let mut on_delta = move |d: Delta<'_>| match d {
            Delta::Text(t) => {
                let _ = txc.send(AgentEvent::Text(t.to_string()));
            }
            Delta::Reasoning(t) => {
                let _ = txc.send(AgentEvent::Reasoning(t.to_string()));
            }
        };
        let req = ChatRequest { base: &base, key: &key, model: &model, messages: &req_msgs, tools: &tool_defs, reasoning_effort: effort };
        let res = match stream_chat(&client, &req, &mut on_delta).await {
            Ok(r) => r,
            Err(e) => {
                let _ = tx.send(AgentEvent::Error(e.message));
                return;
            }
        };
        match res.usage {
            Some(u) => {
                let _ = tx.send(AgentEvent::Usage(u));
            }
            None => {
                let prompt = estimate_tokens(&req_msgs);
                let completion = (res.content.chars().count() / 4) as u64;
                let _ = tx.send(AgentEvent::Usage(Usage { prompt, completion }));
            }
        }

        let calls = res.tool_calls.clone();
        if res.content.is_empty() && calls.is_empty() {
            let _ = tx.send(AgentEvent::Notice(match res.finish_reason.as_deref() {
                Some("length") => "Model yanıtı uzunluk sınırında kesildi.".to_string(),
                _ => "Model boş yanıt döndürdü. Tekrar dene ya da /model ile başka bir model seç.".to_string(),
            }));
            let _ = tx.send(AgentEvent::Done);
            return;
        }
        let assistant = Msg::assistant(res.content, calls.clone());
        msgs.push(assistant.clone());
        let _ = tx.send(AgentEvent::Message(assistant));

        if calls.is_empty() {
            let _ = tx.send(AgentEvent::Done);
            return;
        }

        for call in calls {
            let name = call.function.name.clone();
            let args: Value = match serde_json::from_str(&call.function.arguments) {
                Ok(v) => v,
                Err(e) => {
                    let out = ToolOutput::err(format!("Araç argümanları geçerli JSON değil: {e}. Argümanları düzeltip yeniden çağır."));
                    let _ = tx.send(AgentEvent::ToolStart {
                        id: call.id.clone(),
                        name: name.clone(),
                        title: format!("{name}(?)"),
                        args: Value::Null,
                    });
                    finish_tool(&tx, &mut msgs, &call.id, out);
                    continue;
                }
            };
            let title = tools::title(&name, &args, &ctx.cwd);
            let _ = tx.send(AgentEvent::ToolStart { id: call.id.clone(), name: name.clone(), title: title.clone(), args: args.clone() });

            let mode = shared.mode();
            let perm = tools::permission(&name, &args, mode);
            let key_perm = tools::perm_key(&name, &args);
            let output = match perm {
                Perm::Deny(reason) => ToolOutput::err(reason),
                Perm::Allow => tools::execute(&name, &args, &ctx).await,
                Perm::Ask => {
                    let pre_allowed = shared.allowed.lock().unwrap().contains(&key_perm);
                    let decision = if pre_allowed {
                        Decision::Yes
                    } else {
                        let (rtx, rrx) = oneshot::channel();
                        let _ = tx.send(AgentEvent::Permission {
                            id: call.id.clone(),
                            name: name.clone(),
                            title: title.clone(),
                            detail: tools::permission_detail(&name, &args),
                            key: key_perm.clone(),
                            reply: rtx,
                        });
                        rrx.await.unwrap_or(Decision::No)
                    };
                    match decision {
                        Decision::No => ToolOutput::err(
                            "Kullanıcı bu işlemi reddetti. Aynı işlemi ısrarla tekrarlama; başka bir yol öner ya da kullanıcıya sor.",
                        ),
                        d => {
                            if d == Decision::Always {
                                shared.allowed.lock().unwrap().insert(key_perm);
                            }
                            tools::execute(&name, &args, &ctx).await
                        }
                    }
                }
            };
            finish_tool(&tx, &mut msgs, &call.id, output);
        }
    }
    let _ = tx.send(AgentEvent::Notice(format!("Adım sınırına ({}) ulaşıldı. Devam etmek için bir mesaj yaz.", cfg.max_steps)));
    let _ = tx.send(AgentEvent::Done);
}

fn finish_tool(tx: &UnboundedSender<AgentEvent>, msgs: &mut Vec<Msg>, id: &str, output: ToolOutput) {
    let content = crate::tools::truncate_middle(&output.model, crate::tools::MAX_MODEL_OUTPUT);
    let m = Msg::tool(id, if output.is_error && !content.starts_with("Hata") { format!("Hata: {content}") } else { content });
    msgs.push(m.clone());
    let _ = tx.send(AgentEvent::Message(m));
    let _ = tx.send(AgentEvent::ToolResult { id: id.to_string(), output });
}

/// İptal sonrası yarım kalan araç çağrılarını kapatır (API geçerli kalsın).
pub fn repair_history(history: &mut Vec<Msg>) {
    let mut pending: Vec<String> = Vec::new();
    let mut last_assistant_idx: Option<usize> = None;
    for (i, m) in history.iter().enumerate() {
        if m.role == "assistant" {
            if let Some(calls) = &m.tool_calls {
                pending = calls.iter().map(|c| c.id.clone()).collect();
                last_assistant_idx = Some(i);
            } else {
                pending.clear();
            }
        } else if m.role == "tool" {
            if let Some(id) = &m.tool_call_id {
                pending.retain(|p| p != id);
            }
        }
    }
    if last_assistant_idx.is_some() {
        for id in pending {
            history.push(Msg::tool(&id, "Hata: işlem kullanıcı tarafından iptal edildi.".into()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{FnCall, ToolCall};

    #[test]
    fn repairs_pending_calls() {
        let mut h = vec![
            Msg::user("x"),
            Msg::assistant(
                String::new(),
                vec![ToolCall {
                    id: "a".into(),
                    kind: "function".into(),
                    function: FnCall { name: "bash".into(), arguments: "{}".into() },
                }],
            ),
        ];
        repair_history(&mut h);
        assert_eq!(h.len(), 3);
        assert_eq!(h[2].tool_call_id.as_deref(), Some("a"));
    }

    #[test]
    fn shrink_keeps_recent() {
        let mut msgs: Vec<Msg> = (0..40).map(|_| Msg::tool("x", "a".repeat(20_000))).collect();
        shrink_old_tool_outputs(&mut msgs);
        assert!(msgs[0].content.as_ref().unwrap().len() < 1000);
        assert_eq!(msgs[39].content.as_ref().unwrap().len(), 20_000);
    }
}
