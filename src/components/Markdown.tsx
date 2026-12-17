import { Fragment, memo, useEffect, useMemo, useState, type ReactNode } from "react";
import { Check, Copy } from "lucide-react";
import type { HLJSApi } from "highlight.js";
import { copyText } from "../lib/utils";
import { openExternal } from "../lib/bridge";

/** highlight.js ilk kod bloğunda yüklenir; açılışı hafif tutar. */
let hljsPromise: Promise<HLJSApi> | null = null;
const loadHljs = () => (hljsPromise ??= import("highlight.js/lib/common").then((m) => m.default));

function useHljs() {
  const [h, setH] = useState<HLJSApi | null>(null);
  useEffect(() => {
    let alive = true;
    loadHljs().then((x) => alive && setH(x));
    return () => {
      alive = false;
    };
  }, []);
  return h;
}

export function CodeBlock({ code, lang }: { code: string; lang?: string }) {
  const hljs = useHljs();
  const [copied, setCopied] = useState(false);
  const html = useMemo(() => {
    if (!hljs) return null;
    try {
      if (lang && hljs.getLanguage(lang)) return hljs.highlight(code, { language: lang, ignoreIllegals: true }).value;
      return hljs.highlightAuto(code).value;
    } catch {
      return null;
    }
  }, [hljs, code, lang]);

  return (
    <div className="selectable overflow-hidden rounded-xl border border-line bg-surface/60">
      <div className="flex items-center justify-between border-b border-line px-3.5 py-1.5 text-[12px] text-muted">
        <span className="font-mono">{lang || "kod"}</span>
        <button
          className="flex items-center gap-1.5 rounded-md px-1.5 py-0.5 transition-colors hover:bg-hover hover:text-fg"
          onClick={() => {
            copyText(code);
            setCopied(true);
            setTimeout(() => setCopied(false), 1400);
          }}
        >
          {copied ? <Check size={13} /> : <Copy size={13} />}
          {copied ? "Kopyalandı" : "Kopyala"}
        </button>
      </div>
      <pre className="overflow-x-auto p-3.5 font-mono text-[12.5px] leading-[1.65]">
        {html ? <code dangerouslySetInnerHTML={{ __html: html }} /> : <code>{code}</code>}
      </pre>
    </div>
  );
}

/* ───────────── satır içi biçimler ───────────── */

const INLINE = /(`[^`\n]+`)|(\*\*[^*\n]+\*\*)|(~~[^~\n]+~~)|(\[[^\]\n]+\]\([^)\s]+\))|(\*[^*\s][^*\n]*\*)|(_[^_\s][^_\n]*_)/g;

function inline(text: string): ReactNode[] {
  const out: ReactNode[] = [];
  let last = 0;
  let i = 0;
  for (const m of text.matchAll(INLINE)) {
    const idx = m.index ?? 0;
    if (idx > last) out.push(text.slice(last, idx));
    const t = m[0];
    const key = `i${i++}`;
    if (t.startsWith("`")) out.push(<code key={key}>{t.slice(1, -1)}</code>);
    else if (t.startsWith("**")) out.push(<strong key={key}>{inline(t.slice(2, -2))}</strong>);
    else if (t.startsWith("~~")) out.push(<del key={key}>{inline(t.slice(2, -2))}</del>);
    else if (t.startsWith("[")) {
      const mm = /^\[([^\]]+)\]\(([^)\s]+)\)$/.exec(t)!;
      out.push(
        <a
          key={key}
          href={mm[2]}
          onClick={(e) => {
            e.preventDefault();
            openExternal(mm[2]);
          }}
        >
          {mm[1]}
        </a>,
      );
    } else out.push(<em key={key}>{inline(t.slice(1, -1))}</em>);
    last = idx + t.length;
  }
  if (last < text.length) out.push(text.slice(last));
  return out;
}

/* ───────────── blok ayrıştırıcı ───────────── */

type Node =
  | { t: "code"; lang: string; code: string }
  | { t: "h"; n: number; text: string }
  | { t: "p"; text: string }
  | { t: "hr" }
  | { t: "quote"; text: string }
  | { t: "list"; ordered: boolean; items: { indent: number; text: string }[] }
  | { t: "table"; head: string[]; rows: string[][] };

const cells = (l: string) => l.trim().replace(/^\||\|$/g, "").split("|").map((c) => c.trim());

function parse(src: string): Node[] {
  const lines = src.replace(/\r/g, "").split("\n");
  const nodes: Node[] = [];
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    const fence = /^\s*```\s*([\w+#.-]*)/.exec(line);
    if (fence) {
      const code: string[] = [];
      i++;
      while (i < lines.length && !/^\s*```/.test(lines[i])) code.push(lines[i++]);
      i++;
      nodes.push({ t: "code", lang: fence[1], code: code.join("\n") });
      continue;
    }
    if (!line.trim()) {
      i++;
      continue;
    }
    const h = /^(#{1,4})\s+(.*)$/.exec(line);
    if (h) {
      nodes.push({ t: "h", n: h[1].length, text: h[2] });
      i++;
      continue;
    }
    if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(line)) {
      nodes.push({ t: "hr" });
      i++;
      continue;
    }
    if (/^\s*>/.test(line)) {
      const q: string[] = [];
      while (i < lines.length && /^\s*>/.test(lines[i])) q.push(lines[i++].replace(/^\s*>\s?/, ""));
      nodes.push({ t: "quote", text: q.join("\n") });
      continue;
    }
    if (/^\s*\|.*\|\s*$/.test(line) && i + 1 < lines.length && /^\s*\|?\s*:?-{2,}/.test(lines[i + 1])) {
      const head = cells(line);
      i += 2;
      const rows: string[][] = [];
      while (i < lines.length && /^\s*\|.*\|\s*$/.test(lines[i])) rows.push(cells(lines[i++]));
      nodes.push({ t: "table", head, rows });
      continue;
    }
    const li = /^(\s*)([-*+]|\d+[.)])\s+(.*)$/.exec(line);
    if (li) {
      const ordered = /\d/.test(li[2]);
      const items: { indent: number; text: string }[] = [];
      while (i < lines.length) {
        const m = /^(\s*)([-*+]|\d+[.)])\s+(.*)$/.exec(lines[i]);
        if (!m) break;
        items.push({ indent: Math.min(3, Math.floor(m[1].length / 2)), text: m[3] });
        i++;
      }
      nodes.push({ t: "list", ordered, items });
      continue;
    }
    const p: string[] = [];
    while (
      i < lines.length &&
      lines[i].trim() &&
      !/^\s*```/.test(lines[i]) &&
      !/^(#{1,4})\s/.test(lines[i]) &&
      !/^\s*([-*+]|\d+[.)])\s+/.test(lines[i]) &&
      !/^\s*>/.test(lines[i])
    )
      p.push(lines[i++]);
    nodes.push({ t: "p", text: p.join("\n") });
  }
  return nodes;
}

function Para({ text }: { text: string }) {
  const parts = text.split("\n");
  return (
    <>
      {parts.map((l, i) => (
        <Fragment key={i}>
          {inline(l)}
          {i < parts.length - 1 && <br />}
        </Fragment>
      ))}
    </>
  );
}

function Render({ nodes }: { nodes: Node[] }) {
  return (
    <>
      {nodes.map((n, i) => {
        switch (n.t) {
          case "code":
            return <CodeBlock key={i} code={n.code} lang={n.lang} />;
          case "h": {
            const H = (`h${Math.min(4, n.n)}`) as "h1";
            return <H key={i}>{inline(n.text)}</H>;
          }
          case "hr":
            return <hr key={i} />;
          case "quote":
            return (
              <blockquote key={i}>
                <Render nodes={parse(n.text)} />
              </blockquote>
            );
          case "list": {
            const L = n.ordered ? "ol" : "ul";
            return (
              <L key={i}>
                {n.items.map((it, j) => (
                  <li key={j} style={it.indent ? { marginLeft: `${it.indent * 1.1}em` } : undefined}>
                    {inline(it.text)}
                  </li>
                ))}
              </L>
            );
          }
          case "table":
            return (
              <table key={i}>
                <thead>
                  <tr>
                    {n.head.map((c, j) => (
                      <th key={j}>{inline(c)}</th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {n.rows.map((r, j) => (
                    <tr key={j}>
                      {r.map((c, k) => (
                        <td key={k}>{inline(c)}</td>
                      ))}
                    </tr>
                  ))}
                </tbody>
              </table>
            );
          default:
            return (
              <p key={i}>
                <Para text={n.text} />
              </p>
            );
        }
      })}
    </>
  );
}

export const Markdown = memo(function Markdown({ text, streaming }: { text: string; streaming?: boolean }) {
  const nodes = useMemo(() => parse(text), [text]);
  return (
    <div className={`md selectable ${streaming ? "cursor-blink" : ""}`}>
      <Render nodes={nodes} />
    </div>
  );
});
