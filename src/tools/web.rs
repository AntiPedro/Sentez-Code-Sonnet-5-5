//! web_fetch ve web_search.

use super::{num_arg, str_arg, truncate_middle, ToolCtx, ToolOutput};
use regex::Regex;
use serde_json::Value;
use std::time::Duration;

pub fn html_to_text(html: &str) -> String {
    let mut s = html.to_string();
    for pat in
        [r"(?is)<script.*?</script>", r"(?is)<style.*?</style>", r"(?is)<noscript.*?</noscript>", r"(?is)<svg.*?</svg>", r"(?s)<!--.*?-->"]
    {
        s = Regex::new(pat).unwrap().replace_all(&s, " ").into_owned();
    }
    s = Regex::new(r"(?i)</?(p|div|br|li|tr|h[1-6]|section|article|header|footer|ul|ol|table|pre|blockquote)[^>]*>")
        .unwrap()
        .replace_all(&s, "\n")
        .into_owned();
    s = Regex::new(r"(?s)<[^>]+>").unwrap().replace_all(&s, "").into_owned();
    s = decode_entities(&s);
    let s = Regex::new(r"[ \t\r\x0b\x0c]+").unwrap().replace_all(&s, " ").into_owned();
    let s = Regex::new(r"\n[ ]+").unwrap().replace_all(&s, "\n").into_owned();
    Regex::new(r"\n{3,}").unwrap().replace_all(&s, "\n\n").trim().to_string()
}

fn decode_entities(s: &str) -> String {
    let mut out = s
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&ndash;", "–")
        .replace("&mdash;", "—")
        .replace("&hellip;", "…");
    let re = Regex::new(r"&#(x?)([0-9a-fA-F]+);").unwrap();
    out = re
        .replace_all(&out, |c: &regex::Captures| {
            let radix = if &c[1] == "x" { 16 } else { 10 };
            u32::from_str_radix(&c[2], radix).ok().and_then(char::from_u32).map(|ch| ch.to_string()).unwrap_or_default()
        })
        .into_owned();
    out.replace("&amp;", "&")
}

fn valid_url(u: &str) -> Result<(), String> {
    if !(u.starts_with("http://") || u.starts_with("https://")) {
        return Err("URL http:// ya da https:// ile başlamalı".into());
    }
    Ok(())
}

pub async fn fetch(args: &Value, ctx: &ToolCtx) -> ToolOutput {
    let Some(url) = str_arg(args, "url") else { return ToolOutput::err("url gerekli") };
    if let Err(e) = valid_url(&url) {
        return ToolOutput::err(e);
    }
    let max = num_arg(args, "max_chars").unwrap_or(12_000).clamp(500, 60_000) as usize;
    let resp = match ctx
        .http
        .get(&url)
        .timeout(Duration::from_secs(30))
        .header("Accept", "text/html,application/json,text/plain,*/*")
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => return ToolOutput::err(format!("Çekilemedi: {e}")),
    };
    let status = resp.status();
    let ctype = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let bytes = match resp.bytes().await {
        Ok(b) => b,
        Err(e) => return ToolOutput::err(format!("Gövde okunamadı: {e}")),
    };
    if bytes.iter().take(4096).any(|&b| b == 0) {
        return ToolOutput::err(format!("İkili içerik ({ctype}); metin olarak gösterilemez"));
    }
    let raw = String::from_utf8_lossy(&bytes[..bytes.len().min(3_000_000)]).into_owned();
    let text = if ctype.contains("html") || raw.trim_start().starts_with("<!") || raw.trim_start().starts_with("<html") {
        html_to_text(&raw)
    } else {
        raw
    };
    let body = truncate_middle(&text, max);
    let head = format!("HTTP {} · {}", status.as_u16(), ctype.split(';').next().unwrap_or(""));
    let mut o = ToolOutput::ok(format!("{head}\n\n{body}"), format!("{head} · {} karakter", text.chars().count()));
    o.is_error = !status.is_success();
    o
}

pub async fn search(args: &Value, ctx: &ToolCtx) -> ToolOutput {
    let Some(q) = str_arg(args, "query") else { return ToolOutput::err("query gerekli") };
    // 1) DuckDuckGo HTML
    if let Ok(r) = ctx
        .http
        .post("https://html.duckduckgo.com/html/")
        .timeout(Duration::from_secs(20))
        .form(&[("q", q.as_str())])
        .header("User-Agent", "Mozilla/5.0 (X11; Linux x86_64) SentezCode/1.0")
        .send()
        .await
    {
        if let Ok(html) = r.text().await {
            let results = parse_ddg(&html);
            if !results.is_empty() {
                let n = results.len();
                return ToolOutput::ok(results.join("\n\n"), format!("{n} sonuç"));
            }
        }
    }
    // 2) Vikipedi yedeği
    let mut out = Vec::new();
    for lang in ["tr", "en"] {
        let url = format!("https://{lang}.wikipedia.org/w/api.php");
        let Ok(r) = ctx
            .http
            .get(&url)
            .timeout(Duration::from_secs(15))
            .query(&[("action", "query"), ("list", "search"), ("srsearch", q.as_str()), ("format", "json"), ("srlimit", "5")])
            .send()
            .await
        else {
            continue;
        };
        let Ok(v) = r.json::<Value>().await else { continue };
        if let Some(arr) = v.pointer("/query/search").and_then(|x| x.as_array()) {
            for it in arr {
                let title = it.get("title").and_then(|x| x.as_str()).unwrap_or("");
                let snip = decode_entities(
                    &Regex::new(r"<[^>]+>").unwrap().replace_all(it.get("snippet").and_then(|x| x.as_str()).unwrap_or(""), ""),
                );
                out.push(format!("{title}\nhttps://{lang}.wikipedia.org/wiki/{}\n{snip}", title.replace(' ', "_")));
            }
        }
        if !out.is_empty() {
            break;
        }
    }
    if out.is_empty() {
        return ToolOutput::ok("Sonuç bulunamadı.", "sonuç yok");
    }
    let n = out.len();
    ToolOutput::ok(out.join("\n\n"), format!("{n} sonuç (Vikipedi)"))
}

fn parse_ddg(html: &str) -> Vec<String> {
    let link = Regex::new(r#"(?s)<a[^>]*class="result__a"[^>]*href="([^"]+)"[^>]*>(.*?)</a>"#).unwrap();
    let snip = Regex::new(r#"(?s)<a[^>]*class="result__snippet"[^>]*>(.*?)</a>"#).unwrap();
    let tag = Regex::new(r"<[^>]+>").unwrap();
    let snippets: Vec<String> = snip.captures_iter(html).map(|c| decode_entities(&tag.replace_all(&c[1], "")).trim().to_string()).collect();
    let mut out = Vec::new();
    for (i, c) in link.captures_iter(html).enumerate().take(8) {
        let mut href = c[1].to_string();
        if let Some(pos) = href.find("uddg=") {
            let enc = &href[pos + 5..];
            let enc = enc.split('&').next().unwrap_or(enc);
            href = percent_decode(enc);
        } else if href.starts_with("//") {
            href = format!("https:{href}");
        }
        let title = decode_entities(&tag.replace_all(&c[2], "")).trim().to_string();
        out.push(format!("{title}\n{href}\n{}", snippets.get(i).cloned().unwrap_or_default()));
    }
    out
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_text() {
        let t =
            html_to_text("<html><style>x{}</style><body><h1>Başlık</h1><p>Merhaba &amp; selam</p><script>alert(1)</script></body></html>");
        assert!(t.contains("Başlık"));
        assert!(t.contains("Merhaba & selam"));
        assert!(!t.contains("alert"));
    }

    #[test]
    fn pct() {
        assert_eq!(percent_decode("https%3A%2F%2Fexample.com%2Fa%20b"), "https://example.com/a b");
    }
}
