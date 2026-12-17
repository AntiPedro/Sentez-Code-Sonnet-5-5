//! Kare çizimi: sohbet, durum çubuğu, giriş kutusu, izin istemi, model seçici.

use super::app::{App, Block, BlockKind, Overlay, Phase, ToolStatus, SLASH};
use super::markdown::{clip, render_markdown, text_width, wrap_plain, wrap_spans};
use super::theme;
use crate::config::{pretty_name, PermMode, MODELS};
use crate::tools::{OutKind, ToolOutput};
use crate::util;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block as RBlock, BorderType, Borders, Clear, Padding, Paragraph};
use ratatui::Frame;

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

#[derive(Clone)]
struct WelcomeInfo {
    cwd: String,
    model: String,
    effort: &'static str,
    provider: &'static str,
    has_key: bool,
    is_nvidia: bool,
    memory: Option<String>,
}

fn sp(s: impl Into<String>, st: Style) -> Span<'static> {
    Span::styled(s.into(), st)
}

// ───────────────────────── blok → satırlar ─────────────────────────

fn welcome_lines(w: &WelcomeInfo, width: usize) -> Vec<Line<'static>> {
    let box_w = width.clamp(20, 60);
    let inner = box_w - 2;
    let mut out = Vec::new();
    let top = format!("╭{}╮", "─".repeat(inner));
    let bot = format!("╰{}╯", "─".repeat(inner));
    let row = |spans: Vec<Span<'static>>| -> Line<'static> {
        let used: usize = spans.iter().map(|s| s.width()).sum();
        let mut v = vec![sp("│", theme::dim())];
        v.extend(spans);
        v.push(sp(" ".repeat(inner.saturating_sub(used)), theme::base()));
        v.push(sp("│", theme::dim()));
        Line::from(v)
    };
    let ver = format!("v{}", crate::config::VERSION);
    let title_l = " ◆ Sentez Code";
    let gap = inner.saturating_sub(text_width(title_l) + text_width(&ver) + 1);
    out.push(Line::from(sp(top, theme::dim())));
    out.push(row(vec![sp(title_l, theme::bold()), sp(" ".repeat(gap), theme::base()), sp(ver, theme::dim())]));
    out.push(row(vec![]));
    out.push(row(vec![sp(format!("   {} · {} · {}", w.model, w.effort, w.provider), theme::muted())]));
    out.push(row(vec![sp(format!("   {}", clip(&w.cwd, inner.saturating_sub(4))), theme::muted())]));
    out.push(Line::from(sp(bot, theme::dim())));
    out.push(Line::default());
    out.push(Line::from(vec![
        sp(" /help", theme::bold()),
        sp(" komutlar  ", theme::muted()),
        sp("/model", theme::bold()),
        sp(" model  ", theme::muted()),
        sp("/init", theme::bold()),
        sp(" SENTEZ.md  ", theme::muted()),
        sp("Shift+Tab", theme::bold()),
        sp(" izin modu", theme::muted()),
    ]));
    if let Some(m) = &w.memory {
        out.push(Line::from(sp(format!(" Proje belleği yüklendi: {m}"), theme::muted())));
    }
    if !w.has_key {
        out.push(Line::default());
        let env = if w.is_nvidia { "NVIDIA_API_KEY" } else { "SENTEZ_API_KEY" };
        out.extend(wrap_plain(
            &format!("API anahtarı yok. `/key <anahtar>` yaz ya da {env} ortam değişkenini tanımla. NVIDIA NIM anahtarı: build.nvidia.com"),
            width.saturating_sub(3),
            theme::warn(),
            vec![sp(" ! ", theme::warn())],
            vec![sp("   ", theme::base())],
        ));
    }
    out
}

fn out_lines(out: &ToolOutput, status: ToolStatus, width: usize, expanded: bool) -> Vec<Line<'static>> {
    let (max, text_style) = match (&out.kind, status) {
        (OutKind::Todos, _) => (50, theme::base()),
        (OutKind::Diff, _) => (if expanded { 80 } else { 16 }, theme::muted()),
        (_, ToolStatus::Err) => (if expanded { 120 } else { 10 }, theme::err()),
        (_, ToolStatus::Denied) => (3, theme::warn()),
        _ => (if expanded { 150 } else { 8 }, theme::muted()),
    };
    let text = if status == ToolStatus::Denied { "reddedildi".to_string() } else { out.display.clone() };
    let all: Vec<&str> = text.lines().collect();
    let shown = all.len().min(max);
    let w = width.saturating_sub(5).max(8);
    let mut res = Vec::new();
    for (i, l) in all.iter().take(shown).enumerate() {
        let lead = if i == 0 { "  ⎿  " } else { "     " };
        let l = l.replace('\t', "  ");
        let (body, st) = match out.kind {
            OutKind::Diff if i > 0 => {
                if let Some(r) = l.strip_prefix("+ ") {
                    (format!("+ {r}"), theme::ok())
                } else if let Some(r) = l.strip_prefix("- ") {
                    (format!("- {r}"), theme::err())
                } else {
                    (l.clone(), theme::dim())
                }
            }
            OutKind::Todos => {
                if let Some(r) = l.strip_prefix("[x] ") {
                    (format!("☒ {r}"), theme::dim().add_modifier(Modifier::CROSSED_OUT))
                } else if let Some(r) = l.strip_prefix("[~] ") {
                    (format!("◼ {r}"), theme::bold())
                } else if let Some(r) = l.strip_prefix("[ ] ") {
                    (format!("☐ {r}"), theme::base())
                } else {
                    (l.clone(), text_style)
                }
            }
            _ => (l.clone(), text_style),
        };
        res.push(Line::from(vec![sp(lead, theme::dim()), sp(clip(&body, w), st)]));
    }
    if all.len() > shown {
        res.push(Line::from(vec![
            sp("     ", theme::dim()),
            sp(format!("… +{} satır (ctrl+o ile genişlet)", all.len() - shown), theme::dim()),
        ]));
    }
    res
}

fn block_lines(b: &Block, width: usize, expanded: bool, tick: u64, wi: &WelcomeInfo) -> Vec<Line<'static>> {
    match &b.kind {
        BlockKind::Welcome => welcome_lines(wi, width),
        BlockKind::User(t) => wrap_plain(t, width, theme::base(), vec![sp("> ", theme::bold())], vec![sp("  ", theme::base())]),
        BlockKind::Assistant(t) => {
            let mut l = render_markdown(t, width, 2);
            if let Some(first) = l.first_mut() {
                if first.spans.first().map(|s| s.content.as_ref() == "  ").unwrap_or(false) {
                    first.spans[0] = sp("● ", theme::base());
                }
            }
            if l.is_empty() {
                l.push(Line::from(sp("●", theme::base())));
            }
            l
        }
        BlockKind::Reasoning { text, done, secs } => {
            let head = if *done { format!("✻ Düşündü · {secs}sn") } else { "✻ Düşünüyor…".to_string() };
            let mut l = vec![Line::from(sp(head, theme::italic_muted()))];
            if expanded {
                l.extend(wrap_plain(
                    text.trim(),
                    width.saturating_sub(2),
                    theme::italic_muted(),
                    vec![sp("  ", theme::base())],
                    vec![sp("  ", theme::base())],
                ));
            } else if !*done {
                if let Some(last) = text.lines().rev().find(|x| !x.trim().is_empty()) {
                    l.push(Line::from(sp(format!("  {}", clip(last.trim(), width.saturating_sub(3))), theme::dim())));
                }
            }
            l
        }
        BlockKind::Tool { title, status, out, .. } => {
            let (dot, dst) = match status {
                ToolStatus::Running => (if (tick / 6) % 2 == 0 { "●" } else { "○" }, theme::muted()),
                ToolStatus::Ok => ("●", theme::ok()),
                ToolStatus::Err => ("●", theme::err()),
                ToolStatus::Denied => ("●", theme::warn()),
            };
            let (name, rest) = match title.find('(') {
                Some(i) => (title[..i].to_string(), title[i..].to_string()),
                None => (title.clone(), String::new()),
            };
            let mut l = vec![Line::from(vec![
                sp(format!("{dot} "), dst),
                sp(name, theme::bold()),
                sp(clip(&rest, width.saturating_sub(4)), theme::muted()),
            ])];
            match (status, out) {
                (ToolStatus::Running, _) => l.push(Line::from(sp("  ⎿  çalışıyor…", theme::dim()))),
                (_, Some(o)) => l.extend(out_lines(o, *status, width, expanded)),
                _ => {}
            }
            l
        }
        BlockKind::Notice(t) => wrap_plain(t, width, theme::warn(), vec![sp("▸ ", theme::warn())], vec![sp("  ", theme::base())]),
        BlockKind::Error(t) => wrap_plain(t, width, theme::err(), vec![sp("✗ ", theme::err())], vec![sp("  ", theme::base())]),
        BlockKind::Info(t) => {
            let mut l = Vec::new();
            for line in t.lines() {
                let st = if !line.starts_with(' ') && !line.is_empty() && t.lines().count() > 3 { theme::bold() } else { theme::muted() };
                l.extend(wrap_spans(
                    &[(line.to_string(), st)],
                    width.saturating_sub(2),
                    vec![sp("  ", theme::base())],
                    vec![sp("    ", theme::base())],
                ));
            }
            l
        }
    }
}

fn spacer_after(blocks: &[Block], i: usize) -> bool {
    let Some(next) = blocks.get(i + 1) else { return false };
    let cur = &blocks[i].kind;
    !matches!((cur, &next.kind), (BlockKind::Tool { .. }, BlockKind::Tool { .. }) | (BlockKind::Reasoning { .. }, _))
}

// ───────────────────────── ana çizim ─────────────────────────

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    if area.width < 12 || area.height < 6 {
        f.render_widget(Paragraph::new("Terminal çok küçük"), area);
        return;
    }
    let width = area.width as usize;
    app.last_input_width = width.saturating_sub(6).max(5);

    // alt bölge yükseklikleri
    let todos: Vec<crate::tools::Todo> = app.ctx.todos.lock().unwrap().clone();
    let show_todos = !todos.is_empty() && todos.iter().any(|t| t.status != "completed");
    let todo_h = if show_todos { todos.len().min(7) as u16 } else { 0 };
    let status_h = 1u16;
    let footer_h = 1u16;

    let (input_lines, input_h): (Vec<Line<'static>>, u16) = if let Some(p) = &app.perm {
        let lines = perm_lines(p, width.saturating_sub(4));
        let h = (lines.len() as u16 + 2).min(area.height.saturating_sub(6));
        (lines, h)
    } else {
        (vec![], 0)
    };
    let rows = app.input.layout(app.last_input_width);
    let visible_rows = rows.len().clamp(1, 8) as u16;
    let box_h = if app.perm.is_some() { input_h } else { visible_rows + 2 };

    let chrome = status_h + footer_h + todo_h + box_h;
    let chat_h = area.height.saturating_sub(chrome).max(1);

    let chunks = Layout::vertical([
        Constraint::Length(chat_h),
        Constraint::Length(todo_h),
        Constraint::Length(status_h),
        Constraint::Length(box_h),
        Constraint::Length(footer_h),
    ])
    .split(area);

    draw_chat(f, app, chunks[0]);
    if show_todos {
        draw_todos(f, &todos, chunks[1]);
    }
    draw_status(f, app, chunks[2]);
    if app.perm.is_some() {
        let blk = RBlock::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(theme::warn())
            .padding(Padding::horizontal(1))
            .title(Span::styled(" İzin gerekli ", theme::warn().add_modifier(Modifier::BOLD)));
        f.render_widget(Paragraph::new(input_lines).block(blk), chunks[3]);
    } else {
        draw_input(f, app, chunks[3], &rows);
    }
    draw_footer(f, app, chunks[4]);

    // açılır pencereler
    if app.perm.is_none() {
        match &app.overlay {
            Overlay::None => draw_slash_popup(f, app, chunks[0], chunks[3]),
            Overlay::Model { sel, effort } => draw_model_picker(f, *sel, *effort, &app.cfg.model, area),
            Overlay::Resume { sel, sessions } => draw_resume(f, *sel, sessions, area),
        }
    }
}

fn draw_chat(f: &mut Frame, app: &mut App, area: Rect) {
    let width = area.width as usize;
    let h = area.height as usize;
    app.viewport_h = h;
    let wi = WelcomeInfo {
        cwd: util::tilde(&app.cwd),
        model: pretty_name(&app.cfg.model),
        effort: app.cfg.effort.label(),
        provider: app.cfg.provider.label(),
        has_key: !app.cfg.api_key().is_empty(),
        is_nvidia: app.cfg.provider == crate::config::Provider::Nvidia,
        memory: crate::prompt::load_memory(&app.cwd).map(|(n, _)| n),
    };
    let expanded = app.verbose;
    let tick = app.tick;
    let mut total = 0usize;
    let n = app.blocks.len();
    for i in 0..n {
        let running = matches!(app.blocks[i].kind, BlockKind::Tool { status: ToolStatus::Running, .. });
        let stale = match &app.blocks[i].cache {
            Some(c) => running || c.width as usize != width || c.rev != app.blocks[i].rev || c.expanded != expanded,
            None => true,
        };
        if stale {
            let lines = block_lines(&app.blocks[i], width, expanded, tick, &wi);
            let rev = app.blocks[i].rev;
            app.blocks[i].cache = Some(super::app::Cache { width: width as u16, rev, expanded, lines });
        }
        total += app.blocks[i].cache.as_ref().map(|c| c.lines.len()).unwrap_or(0);
        if spacer_after(&app.blocks, i) {
            total += 1;
        }
    }
    // kullanıcı yukarı kaydırdıysa görünümü sabit tut
    if app.scroll > 0 && total > app.last_total {
        app.scroll += total - app.last_total;
    }
    app.last_total = total;
    let max_scroll = total.saturating_sub(h);
    app.scroll = app.scroll.min(max_scroll);
    let end = total.saturating_sub(app.scroll);
    let start = end.saturating_sub(h);

    let mut out: Vec<Line<'static>> = Vec::with_capacity(h);
    let mut pos = 0usize;
    for i in 0..n {
        let lines = &app.blocks[i].cache.as_ref().unwrap().lines;
        let len = lines.len();
        if pos + len > start && pos < end {
            let from = start.max(pos) - pos;
            let to = end.min(pos + len) - pos;
            out.extend(lines[from..to].iter().cloned());
        }
        pos += len;
        if spacer_after(&app.blocks, i) {
            if pos >= start && pos < end {
                out.push(Line::default());
            }
            pos += 1;
        }
        if pos >= end {
            break;
        }
    }
    f.render_widget(Paragraph::new(out), area);
}

fn draw_todos(f: &mut Frame, todos: &[crate::tools::Todo], area: Rect) {
    let mut lines = Vec::new();
    for t in todos.iter().take(area.height as usize) {
        let (mark, st) = match t.status.as_str() {
            "completed" => ("☒", theme::dim().add_modifier(Modifier::CROSSED_OUT)),
            "in_progress" => ("◼", theme::bold()),
            _ => ("☐", theme::muted()),
        };
        lines.push(Line::from(vec![sp(format!(" {mark} "), st), sp(clip(&t.content, area.width.saturating_sub(5) as usize), st)]));
    }
    f.render_widget(Paragraph::new(lines), area);
}

fn draw_status(f: &mut Frame, app: &App, area: Rect) {
    let mut spans: Vec<Span<'static>> = Vec::new();
    if app.perm.is_some() {
        spans.push(sp(" ⏸ onay bekleniyor", theme::warn()));
    } else if app.busy {
        let frame = SPINNER[(app.tick as usize) % SPINNER.len()];
        let verb = match app.phase {
            Phase::Thinking | Phase::Idle => "Düşünüyor",
            Phase::Writing => "Yazıyor",
            Phase::Tool => "Çalıştırıyor",
            Phase::Compacting => "Özetliyor",
        };
        let secs = app.busy_since.elapsed().as_secs();
        let mut meta = format!("{} · ↓ {} token", util::fmt_duration(secs), util::fmt_tokens((app.stream_chars / 4) as u64));
        if !app.queue.is_empty() {
            meta.push_str(&format!(" · {} mesaj sırada", app.queue.len()));
        }
        spans.push(sp(format!(" {frame} {verb}… "), theme::bold()));
        spans.push(sp(format!("({meta} · esc durdur)"), theme::dim()));
    }
    if app.scroll > 0 {
        let msg = format!("↓ {} satır aşağıda (PageDown) ", app.scroll);
        let used: usize = spans.iter().map(|s| s.width()).sum();
        let gap = (area.width as usize).saturating_sub(used + text_width(&msg));
        spans.push(sp(" ".repeat(gap), theme::base()));
        spans.push(sp(msg, theme::muted()));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn draw_input(f: &mut Frame, app: &App, area: Rect, rows: &[super::input::Row]) {
    let border = match app.shared.mode() {
        PermMode::Plan => theme::warn(),
        PermMode::Yolo => theme::err(),
        _ => {
            if app.busy {
                theme::dim()
            } else {
                theme::muted()
            }
        }
    };
    let mut blk =
        RBlock::default().borders(Borders::ALL).border_type(BorderType::Rounded).border_style(border).padding(Padding::horizontal(1));
    if app.shared.mode() == PermMode::Plan {
        blk = blk.title(Span::styled(" plan modu ", theme::warn()));
    }
    let inner = blk.inner(area);
    f.render_widget(blk, area);

    let (cur_row, cur_col) = app.input.cursor_pos(rows);
    let vis = inner.height as usize;
    let top = cur_row.saturating_sub(vis.saturating_sub(1));
    let mut lines = Vec::new();
    if app.input.is_empty() {
        lines.push(Line::from(vec![sp("› ", theme::bold()), sp("Bir şey sor, kod yazdır ya da / ile komut gir…", theme::dim())]));
    } else {
        for (i, (s, e)) in rows.iter().enumerate().skip(top).take(vis) {
            let prefix = if i == 0 { sp("› ", theme::bold()) } else { sp("  ", theme::base()) };
            lines.push(Line::from(vec![prefix, sp(app.input.text[*s..*e].to_string(), theme::base())]));
        }
    }
    f.render_widget(Paragraph::new(lines), inner);
    if matches!(app.overlay, Overlay::None) && app.perm.is_none() {
        let x = inner.x + 2 + cur_col as u16;
        let y = inner.y + (cur_row - top) as u16;
        f.set_cursor_position((x.min(inner.x + inner.width.saturating_sub(1)), y));
    }
}

fn draw_footer(f: &mut Frame, app: &App, area: Rect) {
    let w = area.width as usize;
    let left: String = if app.ctrl_c_at.is_some() {
        " Çıkmak için Ctrl+C'ye tekrar bas".to_string()
    } else {
        match app.shared.mode() {
            PermMode::Ask => " / komutlar · shift+tab izin modu · ctrl+o ayrıntı".to_string(),
            m => format!(" ⏵⏵ {} · shift+tab ile değiştir", m.label()),
        }
    };
    let mut right = format!("{} · {}", pretty_name(&app.cfg.model), app.cfg.effort.label());
    if text_width(&left) + right.len() + 20 < w {
        right.push_str(&format!(" · {}", app.cfg.provider.label()));
    }
    if app.ctx_tokens > 0 && text_width(&left) + text_width(&right) + 14 < w {
        right.push_str(&format!(" · {} bağlam", util::fmt_tokens(app.ctx_tokens)));
    }
    right.push(' ');
    let gap = w.saturating_sub(text_width(&left) + text_width(&right));
    let lst = match app.shared.mode() {
        PermMode::Ask => theme::dim(),
        PermMode::Yolo => theme::err(),
        _ => theme::warn(),
    };
    let line = Line::from(vec![sp(clip(&left, w), lst), sp(" ".repeat(gap), theme::base()), sp(right, theme::dim())]);
    f.render_widget(Paragraph::new(line), area);
}

fn perm_lines(p: &super::app::PermReq, width: usize) -> Vec<Line<'static>> {
    let mut l = Vec::new();
    let (name, rest) = match p.title.find('(') {
        Some(i) => (p.title[..i].to_string(), p.title[i..].to_string()),
        None => (p.title.clone(), String::new()),
    };
    let is_bash = p.name == "bash";
    let rest = if is_bash { String::new() } else { rest };
    l.push(Line::from(vec![sp(name, theme::bold()), sp(clip(&rest, width.saturating_sub(10)), theme::muted())]));
    let detail: Vec<&str> = p.detail.lines().collect();
    let skip_first = !is_bash && p.name != "web_fetch" && !detail.is_empty();
    let shown = if is_bash {
        detail.clone()
    } else if skip_first {
        detail[1..].to_vec()
    } else {
        vec![]
    };
    for d in shown.iter().take(14) {
        let st = if d.starts_with("+ ") {
            theme::ok()
        } else if d.starts_with("- ") {
            theme::err()
        } else {
            theme::muted()
        };
        l.push(Line::from(vec![sp("  ", theme::base()), sp(clip(d, width.saturating_sub(2)), st)]));
    }
    if is_bash && detail.len() > 14 {
        l.push(Line::from(sp(format!("  … +{} satır", detail.len() - 14), theme::dim())));
    }
    l.push(Line::default());
    let key_label = p.key.split_once(':').map(|x| x.1).unwrap_or(&p.name).to_string();
    let opts = ["Evet".to_string(), format!("Evet, bu oturumda “{key_label}” için bir daha sorma"), "Hayır".to_string()];
    for (i, o) in opts.iter().enumerate() {
        let selected = i == p.sel;
        let mark = if selected { "❯" } else { " " };
        let st = if selected { theme::bold() } else { theme::muted() };
        l.push(Line::from(vec![sp(format!(" {mark} {}. ", i + 1), st), sp(clip(o, width.saturating_sub(8)), st)]));
    }
    l
}

fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h }
}

fn draw_model_picker(f: &mut Frame, sel: usize, effort: crate::config::Effort, current: &str, area: Rect) {
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut last_series = "";
    for (i, m) in MODELS.iter().enumerate() {
        if m.series != last_series {
            if !last_series.is_empty() {
                lines.push(Line::default());
            }
            lines.push(Line::from(sp(format!(" {}", m.series), theme::dim())));
            last_series = m.series;
        }
        let selected = i == sel;
        let mark = if selected { "❯" } else { " " };
        let cur = if m.id == current { " ✓" } else { "" };
        let st = if selected { theme::bold() } else { theme::base() };
        lines.push(Line::from(vec![
            sp(format!("  {mark} {:<8}", pretty_name(m.id)), st),
            sp(format!("{}{}", m.desc, if m.thinks { " · düşünür" } else { "" }), theme::muted()),
            sp(cur.to_string(), theme::ok()),
        ]));
    }
    lines.push(Line::default());
    let mut eff = vec![sp("  Çaba   ", theme::dim())];
    for e in [crate::config::Effort::Low, crate::config::Effort::Medium, crate::config::Effort::High] {
        let on = e == effort;
        eff.push(sp(format!("{} {}   ", if on { "●" } else { "○" }, e.label()), if on { theme::bold() } else { theme::muted() }));
    }
    lines.push(Line::from(eff));
    lines.push(Line::default());
    lines.push(Line::from(sp("  ↑↓ model · ←→ çaba · Enter seç · Esc iptal", theme::dim())));
    let h = lines.len() as u16 + 2;
    let r = centered(area, 64, h);
    f.render_widget(Clear, r);
    let blk = RBlock::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme::muted())
        .title(Span::styled(" Model ", theme::bold()))
        .title_alignment(Alignment::Left);
    f.render_widget(Paragraph::new(lines).block(blk), r);
}

fn draw_resume(f: &mut Frame, sel: usize, sessions: &[crate::session::Session], area: Rect) {
    let mut lines: Vec<Line<'static>> = Vec::new();
    for (i, s) in sessions.iter().enumerate().take(14) {
        let selected = i == sel;
        let mark = if selected { "❯" } else { " " };
        let st = if selected { theme::bold() } else { theme::base() };
        let when = util::date_from_unix(s.updated);
        let title = if s.title.is_empty() { "(başlıksız)".to_string() } else { s.title.clone() };
        lines.push(Line::from(vec![sp(format!(" {mark} {when}  "), theme::dim()), sp(clip(&title, 48), st)]));
    }
    lines.push(Line::default());
    lines.push(Line::from(sp(" ↑↓ seç · Enter aç · Esc iptal", theme::dim())));
    let h = lines.len() as u16 + 2;
    let r = centered(area, 72, h);
    f.render_widget(Clear, r);
    let blk = RBlock::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme::muted())
        .title(Span::styled(" Oturumlar ", theme::bold()));
    f.render_widget(Paragraph::new(lines).block(blk), r);
}

fn draw_slash_popup(f: &mut Frame, app: &App, chat: Rect, input: Rect) {
    let m = app.slash_matches();
    if m.is_empty() {
        return;
    }
    let n = m.len().min(8);
    let h = n as u16 + 2;
    let w = input.width;
    let y = input.y.saturating_sub(h).max(chat.y);
    let r = Rect { x: input.x, y, width: w, height: input.y.saturating_sub(y) };
    if r.height < 3 {
        return;
    }
    let sel = app.slash_sel.min(m.len() - 1);
    let first = sel.saturating_sub(n.saturating_sub(1));
    let mut lines = Vec::new();
    for (k, idx) in m.iter().enumerate().skip(first).take(n) {
        let (name, args, desc) = SLASH[*idx];
        let selected = k == sel;
        let st = if selected { theme::bold() } else { theme::base() };
        let mark = if selected { "❯" } else { " " };
        lines.push(Line::from(vec![
            sp(format!("{mark} /{name} "), st),
            sp(format!("{args} "), theme::dim()),
            sp(clip(desc, (w as usize).saturating_sub(name.len() + args.len() + 8)), theme::muted()),
        ]));
    }
    f.render_widget(Clear, r);
    let blk = RBlock::default().borders(Borders::ALL).border_type(BorderType::Rounded).border_style(theme::dim());
    f.render_widget(Paragraph::new(lines).block(blk), r);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::AgentEvent;
    use crate::config::Config;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    fn dump(term: &Terminal<TestBackend>) -> String {
        let buf = term.backend().buffer();
        let mut s = String::new();
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                s.push_str(buf[(x, y)].symbol());
            }
            s.push('\n');
        }
        s
    }

    #[test]
    fn renders_conversation() {
        let mut app = App::new(Config::default(), std::env::temp_dir());
        app.submit_text("/help".into());
        app.push(BlockKind::User("Merhaba dünya, bu bir test mesajıdır.".into()));
        app.handle_agent(AgentEvent::Reasoning("düşünüyorum".into()));
        app.handle_agent(AgentEvent::Text(
            "Selam! **Kalın** ve `kod` ile\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```rust\nfn main() {}\n```".into(),
        ));
        app.handle_agent(AgentEvent::ToolStart {
            id: "1".into(),
            name: "bash".into(),
            title: "Bash(ls)".into(),
            args: serde_json::Value::Null,
        });
        app.handle_agent(AgentEvent::ToolResult { id: "1".into(), output: ToolOutput::ok("a\nb", "a\nb") });
        for (w, h) in [(100u16, 30u16), (80, 24), (40, 12), (20, 8)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| draw(f, &mut app)).unwrap();
            let d = dump(&term);
            if w >= 80 {
                assert!(d.contains("Selam!"), "{d}");
                assert!(d.contains("Bash"), "{d}");
                assert!(d.contains("Sentez") || d.contains("Wave"), "{d}");
            }
        }
    }

    #[test]
    fn renders_overlays() {
        let mut app = App::new(Config::default(), std::env::temp_dir());
        app.run_command("/model");
        let mut term = Terminal::new(TestBackend::new(90, 30)).unwrap();
        term.draw(|f| draw(f, &mut app)).unwrap();
        assert!(dump(&term).contains("Wave 2"));
        app.overlay = Overlay::None;
        app.input.set("/mo");
        term.draw(|f| draw(f, &mut app)).unwrap();
        assert!(dump(&term).contains("/model"));
    }
}
