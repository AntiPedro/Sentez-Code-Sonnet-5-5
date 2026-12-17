//! Terminal için hafif Markdown çizici + Unicode genişliğe duyarlı satır sarma.

use super::theme;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

type Styled = (String, Style);

pub fn text_width(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

/// Metni görüntü genişliğine kırpar (sonuna … ekler).
pub fn clip(s: &str, width: usize) -> String {
    if text_width(s) <= width {
        return s.to_string();
    }
    let mut out = String::new();
    let mut w = 0;
    for c in s.chars() {
        let cw = UnicodeWidthChar::width(c).unwrap_or(0);
        if w + cw + 1 > width {
            break;
        }
        out.push(c);
        w += cw;
    }
    out.push('…');
    out
}

struct Atom {
    text: String,
    style: Style,
    ws: bool,
}

fn atoms(spans: &[Styled]) -> Vec<Atom> {
    let mut out = Vec::new();
    for (t, st) in spans {
        let mut cur = String::new();
        let mut cur_ws: Option<bool> = None;
        for c in t.chars() {
            let ws = c.is_whitespace();
            match cur_ws {
                Some(w) if w == ws => cur.push(c),
                Some(w) => {
                    out.push(Atom { text: std::mem::take(&mut cur), style: *st, ws: w });
                    cur.push(c);
                    cur_ws = Some(ws);
                }
                None => {
                    cur.push(c);
                    cur_ws = Some(ws);
                }
            }
        }
        if let Some(w) = cur_ws {
            out.push(Atom { text: cur, style: *st, ws: w });
        }
    }
    out
}

/// Kelime sarmalı; `first`/`rest` satır başı önekleridir (ör. madde işareti ve asılı girinti).
pub fn wrap_spans(spans: &[Styled], width: usize, first: Vec<Span<'static>>, rest: Vec<Span<'static>>) -> Vec<Line<'static>> {
    let first_w: usize = first.iter().map(|s| s.width()).sum();
    let rest_w: usize = rest.iter().map(|s| s.width()).sum();
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut cur: Vec<Span<'static>> = first.clone();
    let mut prefix_w = first_w;
    let mut content_w = 0usize;
    let avail = |pw: usize| width.saturating_sub(pw).max(1);

    macro_rules! newline {
        () => {{
            lines.push(Line::from(std::mem::replace(&mut cur, rest.clone())));
            prefix_w = rest_w;
            content_w = 0;
        }};
    }

    for a in atoms(spans) {
        let w = text_width(&a.text);
        if a.ws {
            if content_w == 0 {
                continue;
            }
            if content_w + w > avail(prefix_w) {
                newline!();
            } else {
                cur.push(Span::styled(a.text, a.style));
                content_w += w;
            }
            continue;
        }
        if content_w + w <= avail(prefix_w) {
            cur.push(Span::styled(a.text, a.style));
            content_w += w;
            continue;
        }
        if content_w > 0 {
            newline!();
        }
        if w <= avail(prefix_w) {
            cur.push(Span::styled(a.text, a.style));
            content_w += w;
        } else {
            // çok uzun kelime: karakter karakter böl
            let mut chunk = String::new();
            let mut cw = 0;
            for c in a.text.chars() {
                let x = UnicodeWidthChar::width(c).unwrap_or(0);
                if cw + x > avail(prefix_w) {
                    cur.push(Span::styled(std::mem::take(&mut chunk), a.style));
                    newline!();
                    cw = 0;
                }
                chunk.push(c);
                cw += x;
            }
            if !chunk.is_empty() {
                cur.push(Span::styled(chunk, a.style));
                content_w = cw;
            }
        }
    }
    if content_w > 0 || lines.is_empty() {
        lines.push(Line::from(cur));
    }
    lines
}

/// Düz metni (satır sonlarını koruyarak) sarar.
pub fn wrap_plain(text: &str, width: usize, style: Style, first: Vec<Span<'static>>, rest: Vec<Span<'static>>) -> Vec<Line<'static>> {
    let mut out = Vec::new();
    for (i, l) in text.split('\n').enumerate() {
        let f = if i == 0 { first.clone() } else { rest.clone() };
        out.extend(wrap_spans(&[(l.trim_end_matches('\r').to_string(), style)], width, f, rest.clone()));
    }
    out
}

/// Satır içi biçimler: `kod`, **kalın**, *italik*, [metin](url).
pub fn parse_inline(s: &str, base: Style) -> Vec<Styled> {
    let chars: Vec<char> = s.chars().collect();
    let mut out: Vec<Styled> = Vec::new();
    let mut buf = String::new();
    let mut i = 0;
    let flush = |buf: &mut String, out: &mut Vec<Styled>| {
        if !buf.is_empty() {
            out.push((std::mem::take(buf), base));
        }
    };
    while i < chars.len() {
        let c = chars[i];
        if c == '`' {
            if let Some(j) = chars[i + 1..].iter().position(|&x| x == '`') {
                flush(&mut buf, &mut out);
                let code: String = chars[i + 1..i + 1 + j].iter().collect();
                out.push((format!(" {code} "), theme::code()));
                i += j + 2;
                continue;
            }
        }
        if c == '*' && chars.get(i + 1) == Some(&'*') {
            if let Some(j) = find_seq(&chars[i + 2..], &['*', '*']) {
                if j > 0 {
                    flush(&mut buf, &mut out);
                    let inner: String = chars[i + 2..i + 2 + j].iter().collect();
                    for (t, st) in parse_inline(&inner, base.add_modifier(Modifier::BOLD)) {
                        out.push((t, st));
                    }
                    i += j + 4;
                    continue;
                }
            }
        }
        if c == '*' && chars.get(i + 1).map(|x| !x.is_whitespace() && *x != '*').unwrap_or(false) {
            if let Some(j) = chars[i + 1..].iter().position(|&x| x == '*') {
                if j > 0 && !chars[i + j].is_whitespace() {
                    flush(&mut buf, &mut out);
                    let inner: String = chars[i + 1..i + 1 + j].iter().collect();
                    out.push((inner, base.add_modifier(Modifier::ITALIC)));
                    i += j + 2;
                    continue;
                }
            }
        }
        if c == '[' {
            if let Some(close) = chars[i + 1..].iter().position(|&x| x == ']') {
                let after = i + 1 + close + 1;
                if chars.get(after) == Some(&'(') {
                    if let Some(end) = chars[after + 1..].iter().position(|&x| x == ')') {
                        flush(&mut buf, &mut out);
                        let label: String = chars[i + 1..i + 1 + close].iter().collect();
                        let url: String = chars[after + 1..after + 1 + end].iter().collect();
                        out.push((label.clone(), base.add_modifier(Modifier::UNDERLINED)));
                        if label != url {
                            out.push((format!(" ({url})"), theme::muted()));
                        }
                        i = after + end + 2;
                        continue;
                    }
                }
            }
        }
        buf.push(c);
        i += 1;
    }
    flush(&mut buf, &mut out);
    out
}

fn find_seq(hay: &[char], needle: &[char]) -> Option<usize> {
    if hay.len() < needle.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|&i| hay[i..i + needle.len()] == *needle)
}

fn sp(s: &str, st: Style) -> Span<'static> {
    Span::styled(s.to_string(), st)
}

fn list_marker(line: &str) -> Option<(usize, String, &str)> {
    let indent = line.len() - line.trim_start().len();
    let t = line.trim_start();
    for m in ["- ", "* ", "+ "] {
        if let Some(rest) = t.strip_prefix(m) {
            return Some((indent, "•".to_string(), rest));
        }
    }
    let digits: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
    if !digits.is_empty() && digits.len() <= 3 {
        let after = &t[digits.len()..];
        if let Some(rest) = after.strip_prefix(". ").or_else(|| after.strip_prefix(") ")) {
            return Some((indent, format!("{digits}."), rest));
        }
    }
    None
}

fn is_table_row(l: &str) -> bool {
    let t = l.trim();
    t.starts_with('|') && t.ends_with('|') && t.len() > 2
}

fn split_row(l: &str) -> Vec<String> {
    let t = l.trim().trim_start_matches('|').trim_end_matches('|');
    t.split('|').map(|c| c.trim().to_string()).collect()
}

fn render_table(rows: &[String], width: usize, indent: usize) -> Vec<Line<'static>> {
    let parsed: Vec<Vec<String>> = rows.iter().map(|r| split_row(r)).collect();
    let is_sep = |r: &Vec<String>| r.iter().all(|c| !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':' || ch == ' '));
    let ncols = parsed.iter().map(|r| r.len()).max().unwrap_or(0);
    let mut widths = vec![0usize; ncols];
    for r in parsed.iter().filter(|r| !is_sep(r)) {
        for (i, c) in r.iter().enumerate() {
            let plain: String = parse_inline(c, theme::base()).iter().map(|s| s.0.clone()).collect();
            widths[i] = widths[i].max(text_width(&plain));
        }
    }
    let total: usize = widths.iter().sum::<usize>() + ncols * 3 + 1 + indent;
    if total > width {
        // sığmıyor: ham metin olarak göster
        return rows
            .iter()
            .map(|r| Line::from(vec![sp(&" ".repeat(indent), theme::base()), sp(&clip(r, width.saturating_sub(indent)), theme::muted())]))
            .collect();
    }
    let mut out = Vec::new();
    let pad = " ".repeat(indent);
    let hline = |l: &str, m: &str, r: &str| -> Line<'static> {
        let mut s = String::from(l);
        for (i, w) in widths.iter().enumerate() {
            s.push_str(&"─".repeat(w + 2));
            s.push_str(if i + 1 == widths.len() { r } else { m });
        }
        Line::from(vec![sp(&pad, theme::base()), sp(&s, theme::dim())])
    };
    out.push(hline("┌", "┬", "┐"));
    let mut header_done = false;
    for r in &parsed {
        if is_sep(r) {
            out.push(hline("├", "┼", "┤"));
            header_done = true;
            continue;
        }
        let mut spans = vec![sp(&pad, theme::base()), sp("│", theme::dim())];
        for (i, w) in widths.iter().enumerate() {
            let cell = r.get(i).cloned().unwrap_or_default();
            let inl = parse_inline(&cell, if !header_done && parsed.len() > 1 { theme::bold() } else { theme::base() });
            let cw: usize = inl.iter().map(|s| text_width(&s.0)).sum();
            spans.push(sp(" ", theme::base()));
            for (t, st) in inl {
                spans.push(Span::styled(t, st));
            }
            spans.push(sp(&" ".repeat(w - cw + 1), theme::base()));
            spans.push(sp("│", theme::dim()));
        }
        out.push(Line::from(spans));
    }
    out.push(hline("└", "┴", "┘"));
    out
}

/// Markdown'ı `width` genişliğinde, `indent` sütun girintiyle satırlara çevirir.
pub fn render_markdown(src: &str, width: usize, indent: usize) -> Vec<Line<'static>> {
    let pad = " ".repeat(indent);
    let inner_w = width.saturating_sub(indent).max(10);
    let mut out: Vec<Line<'static>> = Vec::new();
    let mut in_code = false;
    let mut lines = src.lines().peekable();
    let mut blank_pending = false;

    while let Some(raw) = lines.next() {
        let line = raw.trim_end_matches('\r');
        let trimmed = line.trim_start();

        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            if !in_code {
                in_code = true;
                let lang = trimmed.trim_start_matches('`').trim_start_matches('~').trim();
                if blank_pending {
                    out.push(Line::default());
                    blank_pending = false;
                }
                if !lang.is_empty() {
                    out.push(Line::from(vec![sp(&pad, theme::base()), sp(&format!("▏ {lang}"), theme::dim())]));
                }
            } else {
                in_code = false;
            }
            continue;
        }
        if in_code {
            // kodu karakter genişliğine göre böl, sarma yok
            let max = inner_w.saturating_sub(2);
            let mut chunk = String::new();
            let mut cw = 0;
            let mut first = true;
            let emit = |chunk: &str, first: bool, out: &mut Vec<Line<'static>>| {
                out.push(Line::from(vec![
                    sp(&pad, theme::base()),
                    sp(if first { "▏ " } else { "▏↳" }, theme::dim()),
                    sp(chunk, Style::default().fg(theme::CODE_FG)),
                ]));
            };
            let expanded = line.replace('\t', "    ");
            for c in expanded.chars() {
                let x = UnicodeWidthChar::width(c).unwrap_or(0);
                if cw + x > max && max > 0 {
                    emit(&chunk, first, &mut out);
                    first = false;
                    chunk.clear();
                    cw = 0;
                }
                chunk.push(c);
                cw += x;
            }
            emit(&chunk, first, &mut out);
            continue;
        }

        if line.trim().is_empty() {
            blank_pending = true;
            continue;
        }
        if blank_pending {
            if !out.is_empty() {
                out.push(Line::default());
            }
            blank_pending = false;
        }

        // tablo
        if is_table_row(line) {
            let mut rows = vec![line.to_string()];
            while let Some(n) = lines.peek() {
                if is_table_row(n) {
                    rows.push(lines.next().unwrap().to_string());
                } else {
                    break;
                }
            }
            out.extend(render_table(&rows, width, indent));
            continue;
        }

        // başlık
        let hashes = trimmed.chars().take_while(|&c| c == '#').count();
        if (1..=6).contains(&hashes) && trimmed.chars().nth(hashes) == Some(' ') {
            let text = trimmed[hashes..].trim();
            let st = if hashes <= 2 { theme::bold().add_modifier(Modifier::UNDERLINED) } else { theme::bold() };
            out.extend(wrap_spans(&parse_inline(text, st), inner_w, vec![sp(&pad, theme::base())], vec![sp(&pad, theme::base())]));
            continue;
        }
        // yatay çizgi
        if trimmed.len() >= 3 && trimmed.chars().all(|c| c == '-' || c == '*' || c == '_') && !trimmed.contains(' ') {
            out.push(Line::from(vec![sp(&pad, theme::base()), sp(&"─".repeat(inner_w.min(48)), theme::dim())]));
            continue;
        }
        // alıntı
        if let Some(rest) = trimmed.strip_prefix('>') {
            let rest = rest.trim_start();
            let p = vec![sp(&pad, theme::base()), sp("▎ ", theme::dim())];
            out.extend(wrap_spans(&parse_inline(rest, theme::italic_muted()), width, p.clone(), p));
            continue;
        }
        // liste
        if let Some((ind, marker, rest)) = list_marker(line) {
            let lead = " ".repeat(ind.min(8));
            let m = format!("{lead}{marker} ");
            let first = vec![sp(&pad, theme::base()), sp(&m, theme::muted())];
            let rest_p = vec![sp(&pad, theme::base()), sp(&" ".repeat(text_width(&m)), theme::base())];
            out.extend(wrap_spans(&parse_inline(rest, theme::base()), width, first, rest_p));
            continue;
        }
        // paragraf
        let p = vec![sp(&pad, theme::base())];
        out.extend(wrap_spans(&parse_inline(line, theme::base()), width, p.clone(), p));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(lines: &[Line]) -> Vec<String> {
        lines.iter().map(|l| l.spans.iter().map(|s| s.content.to_string()).collect::<String>()).collect()
    }

    #[test]
    fn wraps_words() {
        let l = wrap_plain("merhaba dünya bu uzun bir cümle", 12, theme::base(), vec![], vec![]);
        let p = plain(&l);
        assert!(p.iter().all(|x| text_width(x) <= 12), "{p:?}");
        assert!(p.len() >= 3);
    }

    #[test]
    fn long_word_splits() {
        let l = wrap_plain(&"x".repeat(25), 10, theme::base(), vec![], vec![]);
        assert_eq!(l.len(), 3);
    }

    #[test]
    fn markdown_basic() {
        let md = "# Başlık\n\nBir **kalın** ve `kod`.\n\n- madde bir\n- madde iki\n\n```rust\nfn main() {}\n```";
        let l = plain(&render_markdown(md, 60, 2));
        assert!(l.iter().any(|x| x.contains("Başlık")));
        assert!(l.iter().any(|x| x.contains("• madde bir")));
        assert!(l.iter().any(|x| x.contains("fn main")));
        assert!(!l.iter().any(|x| x.contains("**")));
    }

    #[test]
    fn table_renders() {
        let md = "| a | b |\n|---|---|\n| 1 | 2 |";
        let l = plain(&render_markdown(md, 40, 0));
        assert!(l.iter().any(|x| x.contains('┌')));
    }

    #[test]
    fn clip_works() {
        assert_eq!(clip("abcdef", 4), "abc…");
        assert_eq!(clip("abc", 4), "abc");
    }
}
