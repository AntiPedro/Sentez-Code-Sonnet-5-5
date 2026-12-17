//! TUI uygulama durumu, klavye ve ajan olayları.

use super::input::TextArea;
use crate::agent::{self, AgentEvent, AgentParams, Decision, Shared};
use crate::api::{Msg, Usage};
use crate::config::{pretty_name, Config, Effort, PermMode, Provider, MODELS};
use crate::prompt;
use crate::session::{self, Session};
use crate::tools::{self, ToolCtx, ToolOutput};
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::text::Line;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolStatus {
    Running,
    Ok,
    Err,
    Denied,
}

pub enum BlockKind {
    Welcome,
    User(String),
    Assistant(String),
    Reasoning {
        text: String,
        done: bool,
        secs: u64,
    },
    Tool {
        id: String,
        #[allow(dead_code)]
        name: String,
        title: String,
        status: ToolStatus,
        out: Option<ToolOutput>,
    },
    Notice(String),
    Error(String),
    Info(String),
}

pub struct Cache {
    pub width: u16,
    pub rev: u64,
    pub expanded: bool,
    pub lines: Vec<Line<'static>>,
}

pub struct Block {
    pub kind: BlockKind,
    pub rev: u64,
    pub cache: Option<Cache>,
}

impl Block {
    pub fn new(kind: BlockKind) -> Block {
        Block { kind, rev: 0, cache: None }
    }
}

pub struct PermReq {
    pub title: String,
    pub name: String,
    pub detail: String,
    pub key: String,
    pub reply: Option<oneshot::Sender<Decision>>,
    pub sel: usize,
}

pub enum Overlay {
    None,
    Model { sel: usize, effort: Effort },
    Resume { sel: usize, sessions: Vec<Session> },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Thinking,
    Writing,
    Tool,
    Compacting,
}

pub const SLASH: &[(&str, &str, &str)] = &[
    ("help", "", "Komutları ve kısayolları göster"),
    ("model", "[ad]", "Modeli ve çabayı seç"),
    ("effort", "[düşük|orta|yüksek]", "Düşünme çabasını ayarla"),
    ("provider", "[nvidia|sentez]", "Altyapıyı değiştir"),
    ("key", "<anahtar>", "Seçili altyapı için API anahtarını kaydet"),
    ("permissions", "[sor|otomatik|plan|hepsi]", "İzin modunu göster/değiştir"),
    ("plan", "", "Plan modunu aç/kapat (salt okunur)"),
    ("clear", "", "Yeni sohbet başlat"),
    ("compact", "", "Sohbeti özetleyip bağlamı küçült"),
    ("init", "", "Projeye SENTEZ.md oluştur"),
    ("resume", "", "Bu dizindeki önceki oturumlara dön"),
    ("cost", "", "Token kullanımını göster"),
    ("status", "", "Durum ve ayarlar"),
    ("export", "[dosya]", "Sohbeti Markdown olarak kaydet"),
    ("exit", "", "Çık"),
];

pub struct App {
    pub cfg: Config,
    pub cwd: PathBuf,
    pub blocks: Vec<Block>,
    pub history: Vec<Msg>,
    pub input: TextArea,
    pub input_history: Vec<String>,
    hist_idx: Option<usize>,
    hist_draft: String,
    pub scroll: usize,
    pub last_total: usize,
    pub viewport_h: usize,
    pub busy: bool,
    pub busy_since: Instant,
    pub phase: Phase,
    pub active_tool: String,
    pub stream_chars: usize,
    pub agent_rx: Option<UnboundedReceiver<AgentEvent>>,
    agent_task: Option<JoinHandle<()>>,
    pub shared: Arc<Shared>,
    pub ctx: ToolCtx,
    pub overlay: Overlay,
    pub perm: Option<PermReq>,
    pub session: Session,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub ctx_tokens: u64,
    pub queue: Vec<String>,
    pub should_quit: bool,
    pub ctrl_c_at: Option<Instant>,
    pub verbose: bool,
    pub tick: u64,
    pub dirty: bool,
    pub slash_sel: usize,
    compacting: bool,
    compact_buf: String,
    think_started: Option<Instant>,
    pub last_input_width: usize,
}

impl App {
    pub fn new(cfg: Config, cwd: PathBuf) -> App {
        let shared = Shared::new(cfg.perm_mode);
        let ctx = ToolCtx::new(cwd.clone());
        let session = Session::new(&cwd.to_string_lossy(), &cfg.model);
        let mut app = App {
            cfg,
            cwd,
            blocks: vec![Block::new(BlockKind::Welcome)],
            history: vec![],
            input: TextArea::default(),
            input_history: session::load_input_history(),
            hist_idx: None,
            hist_draft: String::new(),
            scroll: 0,
            last_total: 0,
            viewport_h: 20,
            busy: false,
            busy_since: Instant::now(),
            phase: Phase::Idle,
            active_tool: String::new(),
            stream_chars: 0,
            agent_rx: None,
            agent_task: None,
            shared,
            ctx,
            overlay: Overlay::None,
            perm: None,
            session,
            tokens_in: 0,
            tokens_out: 0,
            ctx_tokens: 0,
            queue: vec![],
            should_quit: false,
            ctrl_c_at: None,
            verbose: false,
            tick: 0,
            dirty: true,
            slash_sel: 0,
            compacting: false,
            compact_buf: String::new(),
            think_started: None,
            last_input_width: 60,
        };
        app.dirty = true;
        app
    }

    // ───────────── blok yardımcıları ─────────────

    pub fn push(&mut self, kind: BlockKind) {
        self.blocks.push(Block::new(kind));
        self.dirty = true;
    }

    pub fn info(&mut self, s: impl Into<String>) {
        self.push(BlockKind::Info(s.into()));
        self.scroll = 0;
    }

    fn touch_last(&mut self) {
        if let Some(b) = self.blocks.last_mut() {
            b.rev += 1;
        }
        self.dirty = true;
    }

    pub fn refresh_welcome(&mut self) {
        if let Some(b) = self.blocks.first_mut() {
            if matches!(b.kind, BlockKind::Welcome) {
                b.rev += 1;
            }
        }
    }

    fn finish_reasoning(&mut self) {
        if let Some(t0) = self.think_started.take() {
            let secs = t0.elapsed().as_secs();
            if let Some(b) = self.blocks.last_mut() {
                if let BlockKind::Reasoning { done, secs: s, .. } = &mut b.kind {
                    *done = true;
                    *s = secs;
                    b.rev += 1;
                }
            }
        }
    }

    // ───────────── ajan ─────────────

    fn spawn_agent(&mut self, history: Vec<Msg>, use_tools: bool) {
        let (tx, rx) = unbounded_channel();
        let params = AgentParams { cfg: self.cfg.clone(), history, ctx: self.ctx.clone(), shared: self.shared.clone(), use_tools };
        self.agent_task = Some(tokio::spawn(agent::run(params, tx)));
        self.agent_rx = Some(rx);
        self.busy = true;
        self.busy_since = Instant::now();
        self.phase = Phase::Thinking;
        self.stream_chars = 0;
        self.scroll = 0;
        self.dirty = true;
    }

    pub fn start_run(&mut self, display: String, prompt_text: String) {
        self.push(BlockKind::User(display));
        self.history.push(Msg::user(prompt_text));
        let h = self.history.clone();
        self.spawn_agent(h, true);
    }

    pub fn abort_run(&mut self) {
        if let Some(t) = self.agent_task.take() {
            t.abort();
        }
        self.agent_rx = None;
        self.perm = None;
        self.busy = false;
        self.phase = Phase::Idle;
        self.think_started = None;
        for b in self.blocks.iter_mut() {
            if let BlockKind::Tool { status, out, .. } = &mut b.kind {
                if *status == ToolStatus::Running {
                    *status = ToolStatus::Err;
                    *out = Some(ToolOutput::err("iptal edildi"));
                    b.rev += 1;
                }
            }
        }
        if !self.compacting {
            agent::repair_history(&mut self.history);
        }
        self.compacting = false;
        self.compact_buf.clear();
        self.queue.clear();
        self.push(BlockKind::Notice("Durduruldu.".into()));
        self.session.messages = self.history.clone();
        self.session.save();
    }

    pub fn handle_agent(&mut self, ev: AgentEvent) {
        self.dirty = true;
        match ev {
            AgentEvent::Text(t) => {
                self.stream_chars += t.chars().count();
                if self.compacting {
                    self.compact_buf.push_str(&t);
                    return;
                }
                self.finish_reasoning();
                self.phase = Phase::Writing;
                if let Some(Block { kind: BlockKind::Assistant(s), .. }) = self.blocks.last_mut() {
                    s.push_str(&t);
                    self.touch_last();
                } else {
                    self.push(BlockKind::Assistant(t));
                }
            }
            AgentEvent::Reasoning(t) => {
                self.stream_chars += t.chars().count() / 2;
                if self.compacting {
                    return;
                }
                self.phase = Phase::Thinking;
                if self.think_started.is_none() {
                    self.think_started = Some(Instant::now());
                }
                if let Some(Block { kind: BlockKind::Reasoning { text, done: false, .. }, .. }) = self.blocks.last_mut() {
                    text.push_str(&t);
                    self.touch_last();
                } else {
                    self.push(BlockKind::Reasoning { text: t, done: false, secs: 0 });
                }
            }
            AgentEvent::Message(m) => {
                if !self.compacting {
                    self.history.push(m);
                }
            }
            AgentEvent::ToolStart { id, name, title, .. } => {
                self.finish_reasoning();
                self.phase = Phase::Tool;
                self.active_tool = title.clone();
                self.push(BlockKind::Tool { id, name, title, status: ToolStatus::Running, out: None });
            }
            AgentEvent::Permission { name, title, detail, key, reply, .. } => {
                self.perm = Some(PermReq { title, name, detail, key, reply: Some(reply), sel: 0 });
            }
            AgentEvent::ToolResult { id, output } => {
                self.phase = Phase::Thinking;
                for b in self.blocks.iter_mut().rev() {
                    if let BlockKind::Tool { id: bid, status, out, .. } = &mut b.kind {
                        if *bid == id {
                            *status = if !output.is_error {
                                ToolStatus::Ok
                            } else if output.model.starts_with("Kullanıcı bu işlemi reddetti")
                                || output.model.starts_with("Plan modundasın")
                            {
                                ToolStatus::Denied
                            } else {
                                ToolStatus::Err
                            };
                            *out = Some(output);
                            b.rev += 1;
                            break;
                        }
                    }
                }
            }
            AgentEvent::Usage(Usage { prompt, completion }) => {
                self.tokens_in += prompt;
                self.tokens_out += completion;
                self.ctx_tokens = prompt + completion;
                self.session.tokens_in = self.tokens_in;
                self.session.tokens_out = self.tokens_out;
            }
            AgentEvent::Notice(s) => self.push(BlockKind::Notice(s)),
            AgentEvent::Error(e) => {
                self.finish_reasoning();
                self.push(BlockKind::Error(e));
                self.end_run();
            }
            AgentEvent::Done => {
                self.finish_reasoning();
                self.end_run();
            }
        }
    }

    fn end_run(&mut self) {
        self.agent_rx = None;
        self.agent_task = None;
        self.busy = false;
        self.phase = Phase::Idle;
        self.perm = None;
        if self.compacting {
            self.compacting = false;
            let summary = std::mem::take(&mut self.compact_buf);
            if !summary.trim().is_empty() {
                self.history = vec![
                    Msg::user(format!("[Önceki konuşmanın özeti]\n{}", summary.trim())),
                    Msg::assistant("Özeti aldım; kaldığımız yerden devam edebiliriz.".into(), vec![]),
                ];
                self.ctx_tokens = (summary.len() / 4) as u64;
                self.info("Sohbet özetlendi; bağlam küçültüldü.");
            } else {
                self.push(BlockKind::Error("Özet oluşturulamadı; sohbet olduğu gibi duruyor.".into()));
            }
        } else {
            agent::repair_history(&mut self.history);
        }
        self.session.messages = self.history.clone();
        self.session.save();
        if !self.queue.is_empty() && !self.should_quit {
            let next = self.queue.remove(0);
            self.submit_text(next);
        }
    }

    // ───────────── giriş ─────────────

    pub fn handle_event(&mut self, ev: Event) {
        self.dirty = true;
        match ev {
            Event::Key(k) if k.kind != KeyEventKind::Release => self.handle_key(k),
            Event::Paste(s) => {
                if self.perm.is_none() && matches!(self.overlay, Overlay::None) {
                    self.input.insert_str(&s);
                }
            }
            _ => {}
        }
    }

    fn handle_key(&mut self, k: KeyEvent) {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        if !(ctrl && k.code == KeyCode::Char('c')) {
            self.ctrl_c_at = None;
        }
        if self.perm.is_some() {
            return self.key_permission(k);
        }
        match self.overlay {
            Overlay::Model { .. } => return self.key_model(k),
            Overlay::Resume { .. } => return self.key_resume(k),
            Overlay::None => {}
        }
        self.key_normal(k);
    }

    fn key_permission(&mut self, k: KeyEvent) {
        let Some(p) = self.perm.as_mut() else { return };
        let mut decide: Option<Decision> = None;
        match k.code {
            KeyCode::Up => p.sel = (p.sel + 2) % 3,
            KeyCode::Down | KeyCode::Tab => p.sel = (p.sel + 1) % 3,
            KeyCode::Char('1') | KeyCode::Char('y') | KeyCode::Char('e') => decide = Some(Decision::Yes),
            KeyCode::Char('2') | KeyCode::Char('a') => decide = Some(Decision::Always),
            KeyCode::Char('3') | KeyCode::Char('n') | KeyCode::Char('h') | KeyCode::Esc => decide = Some(Decision::No),
            KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => decide = Some(Decision::No),
            KeyCode::Enter => {
                decide = Some(match p.sel {
                    0 => Decision::Yes,
                    1 => Decision::Always,
                    _ => Decision::No,
                })
            }
            _ => {}
        }
        if let Some(d) = decide {
            if let Some(mut p) = self.perm.take() {
                if let Some(r) = p.reply.take() {
                    let _ = r.send(d);
                }
                if d == Decision::No {
                    self.phase = Phase::Thinking;
                }
            }
        }
    }

    fn key_model(&mut self, k: KeyEvent) {
        let Overlay::Model { sel, effort } = &mut self.overlay else { return };
        let n = MODELS.len();
        match k.code {
            KeyCode::Up => *sel = (*sel + n - 1) % n,
            KeyCode::Down => *sel = (*sel + 1) % n,
            KeyCode::Left => *effort = effort.prev(),
            KeyCode::Right => *effort = effort.next(),
            KeyCode::Esc | KeyCode::Char('q') => self.overlay = Overlay::None,
            KeyCode::Enter => {
                let (m, e) = (MODELS[*sel].id.to_string(), *effort);
                self.overlay = Overlay::None;
                self.set_model(&m, Some(e));
            }
            _ => {}
        }
    }

    fn key_resume(&mut self, k: KeyEvent) {
        let Overlay::Resume { sel, sessions } = &mut self.overlay else { return };
        let n = sessions.len().max(1);
        match k.code {
            KeyCode::Up => *sel = (*sel + n - 1) % n,
            KeyCode::Down => *sel = (*sel + 1) % n,
            KeyCode::Esc | KeyCode::Char('q') => self.overlay = Overlay::None,
            KeyCode::Enter => {
                let chosen = sessions.get(*sel).cloned();
                self.overlay = Overlay::None;
                if let Some(s) = chosen {
                    self.load_session(s);
                }
            }
            _ => {}
        }
    }

    pub fn slash_matches(&self) -> Vec<usize> {
        let t = &self.input.text;
        if !t.starts_with('/') || t.contains(' ') || t.contains('\n') {
            return vec![];
        }
        let q = &t[1..];
        SLASH.iter().enumerate().filter(|(_, (n, _, _))| n.starts_with(q)).map(|(i, _)| i).collect()
    }

    fn input_width(&self) -> usize {
        // render ile uyumlu yaklaşık genişlik; tam değer render sırasında kullanılır
        self.last_input_width.max(10)
    }

    fn key_normal(&mut self, k: KeyEvent) {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        let alt = k.modifiers.contains(KeyModifiers::ALT);
        let shift = k.modifiers.contains(KeyModifiers::SHIFT);
        let matches = self.slash_matches();
        let popup = !matches.is_empty();
        match k.code {
            KeyCode::Char('c') if ctrl => {
                if self.busy {
                    self.abort_run();
                } else if !self.input.is_empty() {
                    self.input.take();
                } else if self.ctrl_c_at.map(|t| t.elapsed().as_secs() < 2).unwrap_or(false) {
                    self.quit();
                } else {
                    self.ctrl_c_at = Some(Instant::now());
                }
            }
            KeyCode::Char('d') if ctrl => {
                if self.input.is_empty() {
                    self.quit();
                } else {
                    self.input.delete();
                }
            }
            KeyCode::Esc => {
                if self.busy {
                    self.abort_run();
                } else if !self.input.is_empty() {
                    self.input.take();
                } else {
                    self.scroll = 0;
                }
            }
            KeyCode::Enter => {
                if alt || shift {
                    self.input.insert_char('\n');
                } else if self.input.text.ends_with('\\') {
                    self.input.backspace();
                    self.input.insert_char('\n');
                } else if popup {
                    let sel = self.slash_sel.min(matches.len() - 1);
                    let (name, args, _) = SLASH[matches[sel]];
                    let typed_exact = self.input.text.trim_start_matches('/') == name;
                    if typed_exact || args.is_empty() {
                        self.input.take();
                        self.run_command(&format!("/{name}"));
                    } else {
                        self.input.set(&format!("/{name} "));
                    }
                    self.slash_sel = 0;
                } else {
                    let text = self.input.take();
                    self.submit_text(text);
                }
            }
            KeyCode::Char('j') if ctrl => self.input.insert_char('\n'),
            KeyCode::Tab => {
                if popup {
                    let sel = self.slash_sel.min(matches.len() - 1);
                    let name = SLASH[matches[sel]].0;
                    self.input.set(&format!("/{name} "));
                    self.slash_sel = 0;
                }
            }
            KeyCode::BackTab => self.cycle_mode(),
            KeyCode::Up => {
                if popup {
                    self.slash_sel = (self.slash_sel + matches.len() - 1) % matches.len();
                } else if !self.input.up(self.input_width()) {
                    self.history_prev();
                }
            }
            KeyCode::Down => {
                if popup {
                    self.slash_sel = (self.slash_sel + 1) % matches.len();
                } else if !self.input.down(self.input_width()) {
                    self.history_next();
                }
            }
            KeyCode::PageUp => {
                let step = self.viewport_h.saturating_sub(2).max(1);
                self.scroll = (self.scroll + step).min(self.last_total.saturating_sub(self.viewport_h));
            }
            KeyCode::PageDown => {
                let step = self.viewport_h.saturating_sub(2).max(1);
                self.scroll = self.scroll.saturating_sub(step);
            }
            KeyCode::Left => {
                if ctrl || alt {
                    self.input.word_left()
                } else {
                    self.input.left()
                }
            }
            KeyCode::Right => {
                if ctrl || alt {
                    self.input.word_right()
                } else {
                    self.input.right()
                }
            }
            KeyCode::Home => self.input.home(),
            KeyCode::End => self.input.end(),
            KeyCode::Char('a') if ctrl => self.input.home(),
            KeyCode::Char('e') if ctrl => self.input.end(),
            KeyCode::Char('u') if ctrl => self.input.kill_to_start(),
            KeyCode::Char('k') if ctrl => self.input.kill_to_end(),
            KeyCode::Char('w') if ctrl => self.input.delete_word_back(),
            KeyCode::Char('o') if ctrl => {
                self.verbose = !self.verbose;
                for b in self.blocks.iter_mut() {
                    b.cache = None;
                }
            }
            KeyCode::Char('l') if ctrl => {
                self.scroll = 0;
            }
            KeyCode::Char('b') if alt => self.input.word_left(),
            KeyCode::Char('f') if alt => self.input.word_right(),
            KeyCode::Backspace => {
                if alt {
                    self.input.delete_word_back()
                } else {
                    self.input.backspace()
                }
            }
            KeyCode::Delete => self.input.delete(),
            KeyCode::Char(c) if !ctrl && !alt => {
                self.input.insert_char(c);
                self.slash_sel = 0;
                self.hist_idx = None;
            }
            _ => {}
        }
    }

    fn history_prev(&mut self) {
        if self.input_history.is_empty() {
            return;
        }
        let idx = match self.hist_idx {
            None => {
                self.hist_draft = self.input.text.clone();
                self.input_history.len() - 1
            }
            Some(0) => 0,
            Some(i) => i - 1,
        };
        self.hist_idx = Some(idx);
        let h = self.input_history[idx].clone();
        self.input.set(&h);
    }

    fn history_next(&mut self) {
        match self.hist_idx {
            None => {}
            Some(i) if i + 1 < self.input_history.len() => {
                self.hist_idx = Some(i + 1);
                let h = self.input_history[i + 1].clone();
                self.input.set(&h);
            }
            Some(_) => {
                self.hist_idx = None;
                let d = std::mem::take(&mut self.hist_draft);
                self.input.set(&d);
            }
        }
    }

    pub fn quit(&mut self) {
        if self.busy {
            if let Some(t) = self.agent_task.take() {
                t.abort();
            }
            agent::repair_history(&mut self.history);
        }
        self.session.messages = self.history.clone();
        self.session.save();
        self.should_quit = true;
    }

    pub fn cycle_mode(&mut self) {
        let m = self.shared.mode().cycle();
        self.set_mode(m);
    }

    pub fn set_mode(&mut self, m: PermMode) {
        *self.shared.mode.lock().unwrap() = m;
        self.cfg.perm_mode = m;
        self.dirty = true;
    }

    pub fn set_model(&mut self, id: &str, effort: Option<Effort>) {
        self.cfg.model = id.to_string();
        if let Some(e) = effort {
            self.cfg.effort = e;
        }
        let _ = self.cfg.save();
        self.refresh_welcome();
        let label = if MODELS.iter().any(|m| m.id == id) { pretty_name(id) } else { id.to_string() };
        self.info(format!("Model: {label} · çaba: {}", self.cfg.effort.label()));
    }

    // ───────────── gönderme & komutlar ─────────────

    pub fn submit_text(&mut self, text: String) {
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        if self.input_history.last().map(|l| l != &text).unwrap_or(true) {
            self.input_history.push(text.clone());
            session::append_input_history(&text);
        }
        self.hist_idx = None;
        if text.starts_with('/') && !text.starts_with("//") {
            let name = text[1..].split_whitespace().next().unwrap_or("");
            if SLASH.iter().any(|(n, _, _)| *n == name) {
                self.run_command(&text);
                return;
            }
            self.push(BlockKind::Error(format!("Bilinmeyen komut: /{name}. Komutlar için /help")));
            return;
        }
        if self.busy {
            self.queue.push(text);
            self.info("Mesaj sıraya alındı; model işini bitirince gönderilecek.");
            return;
        }
        self.start_run(text.clone(), text);
    }

    pub fn run_command(&mut self, line: &str) {
        let line = line.trim();
        let mut parts = line[1..].splitn(2, char::is_whitespace);
        let cmd = parts.next().unwrap_or("");
        let arg = parts.next().unwrap_or("").trim().to_string();
        match cmd {
            "help" => self.info(help_text()),
            "exit" | "quit" => self.quit(),
            "clear" | "new" => {
                if self.busy {
                    self.abort_run();
                }
                self.history.clear();
                self.blocks = vec![Block::new(BlockKind::Welcome)];
                self.session = Session::new(&self.cwd.to_string_lossy(), &self.cfg.model);
                self.tokens_in = 0;
                self.tokens_out = 0;
                self.ctx_tokens = 0;
                self.scroll = 0;
                self.ctx.read_files.lock().unwrap().clear();
                self.ctx.todos.lock().unwrap().clear();
            }
            "model" => {
                if arg.is_empty() {
                    let sel = MODELS.iter().position(|m| m.id == self.cfg.model).unwrap_or(0);
                    self.overlay = Overlay::Model { sel, effort: self.cfg.effort };
                } else {
                    let want = arg.to_lowercase().replace(' ', "-");
                    let found = MODELS.iter().find(|m| m.id == want || m.id == format!("sentez-{want}") || m.id.trim_start_matches("sentez-") == want);
                    match found {
                        Some(m) => self.set_model(m.id, None),
                        None => self.set_model(&arg, None), // ham model kimliği
                    }
                }
            }
            "effort" => match Effort::parse(&arg) {
                Some(e) => {
                    self.cfg.effort = e;
                    let _ = self.cfg.save();
                    self.info(format!("Çaba: {}", e.label()));
                }
                None => self.info(format!("Çaba: {} (düşük | orta | yüksek)", self.cfg.effort.label())),
            },
            "provider" => match Provider::parse(&arg) {
                Some(p) => {
                    self.cfg.provider = p;
                    let _ = self.cfg.save();
                    self.refresh_welcome();
                    let has = !self.cfg.api_key().is_empty();
                    self.info(format!("Altyapı: {}{}", p.label(), if has { "" } else { " — API anahtarı yok, /key ile ekle" }));
                }
                None => self.info(format!("Altyapı: {} (nvidia | sentez)", self.cfg.provider.label())),
            },
            "key" => {
                if arg.is_empty() {
                    let k = self.cfg.api_key();
                    let masked = if k.is_empty() { "yok".to_string() } else { mask_key(&k) };
                    self.info(format!("{} anahtarı: {masked}\nKaydetmek için: /key <anahtar>", self.cfg.provider.label()));
                } else {
                    self.cfg.set_key(&arg);
                    match self.cfg.save() {
                        Ok(_) => self.info(format!("{} anahtarı kaydedildi ({}).", self.cfg.provider.label(), crate::config::Config::path().display())),
                        Err(e) => self.push(BlockKind::Error(format!("Kaydedilemedi: {e}"))),
                    }
                    self.refresh_welcome();
                }
            }
            "permissions" | "perm" => match PermMode::parse(&arg) {
                Some(m) => {
                    self.set_mode(m);
                    let _ = self.cfg.save();
                    self.info(format!("İzin modu: {}", m.label()));
                }
                None => self.info(format!(
                    "İzin modu: {}\n  sor       — yazma/komut için sorar (varsayılan)\n  otomatik  — dosya düzenlemelerini sormadan yapar\n  plan      — salt okunur, yalnızca plan sunar\n  hepsi     — hiçbir şey sormaz (dikkat!)",
                    self.shared.mode().label()
                )),
            },
            "plan" => {
                if self.shared.mode() == PermMode::Plan {
                    self.set_mode(PermMode::Ask);
                    self.info("Plan modu kapalı.");
                } else {
                    self.set_mode(PermMode::Plan);
                    self.info("Plan modu açık: dosya değiştirilmez, yalnızca plan sunulur.");
                }
            }
            "compact" => {
                if self.busy {
                    self.info("Model çalışırken özetlenemez.");
                } else if self.history.len() < 2 {
                    self.info("Özetlenecek bir sohbet yok.");
                } else {
                    self.compacting = true;
                    self.compact_buf.clear();
                    let mut h = self.history.clone();
                    h.push(Msg::user(prompt::COMPACT_PROMPT));
                    self.spawn_agent(h, false);
                    self.phase = Phase::Compacting;
                }
            }
            "init" => {
                if self.busy {
                    self.info("Model çalışırken başlatılamaz.");
                } else {
                    self.start_run("/init".into(), prompt::INIT_PROMPT.into());
                }
            }
            "resume" => {
                let sessions = session::list_for_cwd(&self.cwd.to_string_lossy(), 20);
                if sessions.is_empty() {
                    self.info("Bu dizinde kayıtlı oturum yok.");
                } else {
                    self.overlay = Overlay::Resume { sel: 0, sessions };
                }
            }
            "cost" => {
                self.info(format!(
                    "Bu oturumda: {} giriş + {} çıkış token · bağlam ≈ {}\nModel: {} · {}",
                    crate::util::fmt_tokens(self.tokens_in),
                    crate::util::fmt_tokens(self.tokens_out),
                    crate::util::fmt_tokens(self.ctx_tokens),
                    pretty_name(&self.cfg.model),
                    self.cfg.provider.label()
                ));
            }
            "status" => {
                let key = self.cfg.api_key();
                self.info(format!(
                    "Sentez Code v{}\nDizin: {}\nModel: {} ({})\nÇaba: {}\nAltyapı: {} · anahtar: {}\nİzin modu: {}\nProje belleği: {}\nOturum: {}",
                    crate::config::VERSION,
                    self.cwd.display(),
                    pretty_name(&self.cfg.model),
                    self.cfg.real_model(),
                    self.cfg.effort.label(),
                    self.cfg.provider.label(),
                    if key.is_empty() { "yok".into() } else { mask_key(&key) },
                    self.shared.mode().label(),
                    prompt::load_memory(&self.cwd).map(|(n, _)| n).unwrap_or_else(|| "yok (/init ile oluştur)".into()),
                    self.session.id,
                ));
            }
            "export" => {
                let name = if arg.is_empty() { format!("sentez-{}.md", self.session.id) } else { arg };
                let path = self.ctx.resolve(&name);
                match std::fs::write(&path, export_markdown(&self.history)) {
                    Ok(_) => self.info(format!("Sohbet kaydedildi: {}", path.display())),
                    Err(e) => self.push(BlockKind::Error(format!("Kaydedilemedi: {e}"))),
                }
            }
            _ => self.push(BlockKind::Error(format!("Bilinmeyen komut: /{cmd}"))),
        }
        self.dirty = true;
    }

    pub fn load_session(&mut self, s: Session) {
        if self.busy {
            self.abort_run();
        }
        self.history = s.messages.clone();
        self.tokens_in = s.tokens_in;
        self.tokens_out = s.tokens_out;
        self.blocks = vec![Block::new(BlockKind::Welcome)];
        self.blocks.extend(blocks_from_history(&self.history, &self.cwd).into_iter().map(Block::new));
        self.session = s;
        self.push(BlockKind::Info(format!("Oturum geri yüklendi: {}", self.session.title)));
        self.scroll = 0;
    }
}

pub fn mask_key(k: &str) -> String {
    let n = k.chars().count();
    if n <= 10 {
        return "•".repeat(n);
    }
    format!("{}…{}", k.chars().take(6).collect::<String>(), k.chars().skip(n - 4).collect::<String>())
}

pub fn help_text() -> String {
    let mut s = String::from("Komutlar\n");
    for (n, a, d) in SLASH {
        let left = format!("/{n} {a}");
        s.push_str(&format!("  {left:<34}{d}\n"));
    }
    s.push_str(
        "\nKısayollar\n  Enter                  gönder\n  Alt+Enter / Ctrl+J     yeni satır (ya da satır sonuna \\)\n  Esc                    çalışan işi durdur / girişi temizle\n  Ctrl+C                 durdur · boşken iki kez: çık\n  Shift+Tab              izin modunu değiştir (sor → otomatik → plan → hepsi)\n  PageUp / PageDown      sohbette kaydır\n  Ctrl+O                 düşünme ve araç çıktılarını genişlet\n  ↑ / ↓                  girdi geçmişi · komut listesi\n  Ctrl+A/E/U/K/W         satır başı/sonu, sil, kelime sil\n\nİpucu: SENTEZ.md dosyasına proje talimatlarını yaz; her oturumda okunur.",
    );
    s
}

pub fn export_markdown(history: &[Msg]) -> String {
    let mut s = String::from("# Sentez Code sohbeti\n\n");
    for m in history {
        match m.role.as_str() {
            "user" => s.push_str(&format!("## Kullanıcı\n\n{}\n\n", m.content.clone().unwrap_or_default())),
            "assistant" => {
                if let Some(c) = &m.content {
                    s.push_str(&format!("## Sentez\n\n{c}\n\n"));
                }
                for t in m.tool_calls.iter().flatten() {
                    s.push_str(&format!("`{}({})`\n\n", t.function.name, tools::short(&t.function.arguments, 200)));
                }
            }
            "tool" => {
                let c = m.content.clone().unwrap_or_default();
                let c: String = c.chars().take(1500).collect();
                s.push_str(&format!("```\n{c}\n```\n\n"));
            }
            _ => {}
        }
    }
    s
}

pub fn blocks_from_history(history: &[Msg], cwd: &std::path::Path) -> Vec<BlockKind> {
    let mut out: Vec<BlockKind> = Vec::new();
    for m in history {
        match m.role.as_str() {
            "user" => out.push(BlockKind::User(m.content.clone().unwrap_or_default())),
            "assistant" => {
                if let Some(c) = &m.content {
                    if !c.is_empty() {
                        out.push(BlockKind::Assistant(c.clone()));
                    }
                }
                for t in m.tool_calls.iter().flatten() {
                    let args: serde_json::Value = serde_json::from_str(&t.function.arguments).unwrap_or(serde_json::Value::Null);
                    out.push(BlockKind::Tool {
                        id: t.id.clone(),
                        name: t.function.name.clone(),
                        title: tools::title(&t.function.name, &args, cwd),
                        status: ToolStatus::Ok,
                        out: None,
                    });
                }
            }
            "tool" => {
                let id = m.tool_call_id.clone().unwrap_or_default();
                let content = m.content.clone().unwrap_or_default();
                for b in out.iter_mut().rev() {
                    if let BlockKind::Tool { id: bid, status, out: o, .. } = b {
                        if *bid == id {
                            let is_err = content.starts_with("Hata");
                            *status = if is_err { ToolStatus::Err } else { ToolStatus::Ok };
                            let first: String = content.lines().take(6).collect::<Vec<_>>().join("\n");
                            let mut t = ToolOutput::ok(content.clone(), first);
                            t.is_error = is_err;
                            *o = Some(t);
                            break;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask() {
        assert_eq!(mask_key("nvapi-abcdefghijklmnop"), "nvapi-…mnop");
        assert_eq!(mask_key("abc"), "•••");
    }

    #[test]
    fn rebuild_blocks() {
        let h = vec![Msg::user("selam"), Msg::assistant("merhaba".into(), vec![])];
        let b = blocks_from_history(&h, std::path::Path::new("/tmp"));
        assert_eq!(b.len(), 2);
    }

    #[test]
    fn help_lists_commands() {
        let h = help_text();
        assert!(h.contains("/model") && h.contains("/compact"));
    }
}
