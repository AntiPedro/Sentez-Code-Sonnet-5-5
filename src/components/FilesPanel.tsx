import { useCallback, useEffect, useState } from "react";
import { ArrowLeft, ChevronRight, File as FileIcon, Folder, FolderOpen, GitBranch, RefreshCw, X } from "lucide-react";
import { api } from "../lib/bridge";
import type { DirEntry, GitInfo } from "../lib/types";
import { baseName } from "../lib/utils";
import { cn } from "../utils/cn";
import { CodeBlock } from "./Markdown";
import { IconButton } from "./ui";

const langOf = (p: string) => {
  const ext = p.split(".").pop()?.toLowerCase() ?? "";
  const map: Record<string, string> = { rs: "rust", ts: "typescript", tsx: "tsx", js: "javascript", jsx: "jsx", py: "python", md: "markdown", yml: "yaml", sh: "bash", toml: "ini", json: "json", html: "xml", css: "css" };
  return map[ext] ?? ext;
};

function Tree({ path, depth, onOpen, tick }: { path: string; depth: number; onOpen: (p: string) => void; tick: number }) {
  const [items, setItems] = useState<DirEntry[] | null>(null);
  const [open, setOpen] = useState<Record<string, boolean>>({});
  useEffect(() => {
    let alive = true;
    api.listDir(path).then((r) => alive && setItems(r)).catch(() => alive && setItems([]));
    return () => {
      alive = false;
    };
  }, [path, tick]);

  if (!items) return <div className="px-3 py-1 text-[12px] text-muted">…</div>;
  return (
    <>
      {items.map((e) => (
        <div key={e.path}>
          <button
            onClick={() => (e.isDir ? setOpen((o) => ({ ...o, [e.path]: !o[e.path] })) : onOpen(e.path))}
            style={{ paddingLeft: 8 + depth * 14 }}
            className="flex h-7 w-full items-center gap-1.5 rounded-md pr-2 text-left text-[13px] transition-colors hover:bg-hover"
          >
            {e.isDir ? <ChevronRight size={12} className={cn("shrink-0 text-muted transition-transform", open[e.path] && "rotate-90")} /> : <span className="w-3 shrink-0" />}
            {e.isDir ? open[e.path] ? <FolderOpen size={14} className="shrink-0 text-muted" /> : <Folder size={14} className="shrink-0 text-muted" /> : <FileIcon size={14} className="shrink-0 text-muted" />}
            <span className="truncate">{e.name}</span>
          </button>
          {e.isDir && open[e.path] && <Tree path={e.path} depth={depth + 1} onOpen={onOpen} tick={tick} />}
        </div>
      ))}
      {items.length === 0 && depth === 0 && <div className="px-3 py-4 text-[12.5px] text-muted">Klasör boş</div>}
    </>
  );
}

function GitDiff({ text }: { text: string }) {
  if (!text.trim()) return <div className="p-4 text-[12.5px] text-muted">Fark yok.</div>;
  return (
    <pre className="selectable overflow-x-auto py-2 font-mono text-[12px] leading-[1.6]">
      {text.split("\n").map((l, i) => {
        const add = l.startsWith("+") && !l.startsWith("+++");
        const del = l.startsWith("-") && !l.startsWith("---");
        const hunk = l.startsWith("@@");
        return (
          <div
            key={i}
            className="whitespace-pre px-3"
            style={{
              color: add ? "var(--c-add)" : del ? "var(--c-del)" : hunk ? "var(--c-fg)" : "var(--c-muted)",
              background: add ? "color-mix(in srgb, var(--c-add) 12%, transparent)" : del ? "color-mix(in srgb, var(--c-del) 12%, transparent)" : undefined,
              fontWeight: hunk ? 600 : undefined,
            }}
          >
            {l || " "}
          </div>
        );
      })}
    </pre>
  );
}

export function FilesPanel({ cwd, refreshKey, onClose }: { cwd: string; refreshKey: number; onClose: () => void }) {
  const [tab, setTab] = useState<"files" | "changes">("files");
  const [tick, setTick] = useState(0);
  const [git, setGit] = useState<GitInfo>(null);
  const [view, setView] = useState<{ title: string; kind: "file" | "diff"; body: string; lang?: string; note?: string } | null>(null);

  const refresh = useCallback(() => {
    setTick((t) => t + 1);
    if (cwd) api.gitStatus(cwd).then(setGit).catch(() => setGit(null));
  }, [cwd]);

  useEffect(() => {
    setView(null);
    refresh();
  }, [cwd, refreshKey, refresh]);

  const openFile = async (path: string) => {
    try {
      const r = await api.readText(path);
      setView({
        title: baseName(path),
        kind: "file",
        lang: langOf(path),
        body: r.binary ? "(ikili dosya — önizleme yok)" : r.content,
        note: r.truncated ? "Dosya büyük olduğu için kısaltıldı." : undefined,
      });
    } catch (e) {
      setView({ title: baseName(path), kind: "file", body: String(e) });
    }
  };

  const openDiff = async (path: string) => {
    const d = await api.gitDiff(cwd, path).catch((e) => String(e));
    setView({ title: path, kind: "diff", body: d });
  };

  return (
    <aside className="files-drawer flex h-full w-[360px] shrink-0 flex-col border-l border-line bg-side">
      <div className="flex h-11 shrink-0 items-center gap-1 border-b border-line px-2">
        {view ? (
          <>
            <IconButton title="Geri" onClick={() => setView(null)}>
              <ArrowLeft size={16} />
            </IconButton>
            <div className="min-w-0 flex-1 truncate text-[13px] font-medium">{view.title}</div>
          </>
        ) : (
          <div className="flex flex-1 gap-0.5 rounded-lg bg-surface p-0.5">
            {(["files", "changes"] as const).map((t) => (
              <button
                key={t}
                onClick={() => setTab(t)}
                className={cn("flex-1 rounded-md px-2 py-1 text-[12.5px] transition-colors", tab === t ? "bg-bg shadow-sm" : "text-muted hover:text-fg")}
              >
                {t === "files" ? "Dosyalar" : `Değişiklikler${git?.files.length ? ` · ${git.files.length}` : ""}`}
              </button>
            ))}
          </div>
        )}
        <IconButton title="Yenile" onClick={refresh}>
          <RefreshCw size={14} />
        </IconButton>
        <IconButton title="Kapat" onClick={onClose}>
          <X size={16} />
        </IconButton>
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto">
        {view ? (
          view.kind === "diff" ? (
            <GitDiff text={view.body} />
          ) : (
            <div className="p-2.5">
              <CodeBlock code={view.body} lang={view.lang} />
              {view.note && <div className="px-1 pt-2 text-[11.5px] text-muted">{view.note}</div>}
            </div>
          )
        ) : tab === "files" ? (
          cwd ? (
            <div className="p-1.5">
              <Tree path={cwd} depth={0} onOpen={openFile} tick={tick} />
            </div>
          ) : (
            <div className="p-4 text-[13px] text-muted">Önce bir proje klasörü seç.</div>
          )
        ) : git ? (
          <div className="p-1.5">
            <div className="flex items-center gap-1.5 px-2 py-1.5 text-[12.5px] text-muted">
              <GitBranch size={13} /> {git.branch}
            </div>
            {git.files.length === 0 && <div className="px-3 py-4 text-[12.5px] text-muted">Değişiklik yok — çalışma ağacı temiz.</div>}
            {git.files.map((f) => (
              <button key={f.path} onClick={() => openDiff(f.path)} className="flex h-7 w-full items-center gap-2 rounded-md px-2 text-left text-[13px] hover:bg-hover">
                <span
                  className="w-6 shrink-0 text-center font-mono text-[11px]"
                  style={{ color: f.status.includes("D") ? "var(--c-del)" : f.status === "M" ? "var(--c-muted)" : "var(--c-add)" }}
                >
                  {f.status === "??" ? "U" : f.status}
                </span>
                <span className="truncate">{f.path}</span>
              </button>
            ))}
          </div>
        ) : (
          <div className="p-4 text-[13px] text-muted">Bu klasör bir git deposu değil.</div>
        )}
      </div>
    </aside>
  );
}
