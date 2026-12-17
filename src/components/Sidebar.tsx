import { useEffect, useMemo, useRef, useState } from "react";
import { ChevronDown, Folder, Loader2, Pencil, Plus, Search, Settings as SettingsIcon, Trash2, X } from "lucide-react";
import type { SessionInfo } from "../lib/types";
import { baseName, groupLabel } from "../lib/utils";
import { cn } from "../utils/cn";

type Props = {
  open: boolean;
  sessions: SessionInfo[];
  activeId: string | null;
  runningIds: Set<string>;
  projectFilter: string | null;
  searchFocusKey: number;
  userName: string;
  providerLabel: string;
  onNew: () => void;
  onSelect: (id: string) => void;
  onDelete: (id: string) => void;
  onRename: (id: string, title: string) => void;
  onFilterProject: (cwd: string | null) => void;
  onSettings: () => void;
};

const nav = "flex h-9 w-full items-center gap-3 rounded-lg px-3 text-left text-[14px] transition-colors hover:bg-hover";

function Row({
  s,
  active,
  running,
  onSelect,
  onDelete,
  onRename,
}: {
  s: SessionInfo;
  active: boolean;
  running: boolean;
  onSelect: () => void;
  onDelete: () => void;
  onRename: (t: string) => void;
}) {
  const [editing, setEditing] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [title, setTitle] = useState(s.title);

  useEffect(() => {
    if (!confirm) return;
    const t = setTimeout(() => setConfirm(false), 2500);
    return () => clearTimeout(t);
  }, [confirm]);

  if (editing) {
    const commit = () => {
      setEditing(false);
      if (title.trim() && title.trim() !== s.title) onRename(title);
      else setTitle(s.title);
    };
    return (
      <input
        autoFocus
        value={title}
        onChange={(e) => setTitle(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === "Enter") commit();
          if (e.key === "Escape") (setTitle(s.title), setEditing(false));
        }}
        className="h-8 w-full rounded-lg bg-bg px-3 text-[13.5px] outline-none ring-1 ring-fg/30"
      />
    );
  }

  return (
    <div className={cn("group relative flex h-8 items-center rounded-lg transition-colors", active ? "bg-hover" : "hover:bg-hover")}>
      <button onClick={onSelect} onDoubleClick={() => setEditing(true)} className="flex h-full min-w-0 flex-1 items-center gap-2 px-3 text-left text-[13.5px]" title={`${s.title}\n${s.cwd}`}>
        {running && <Loader2 size={13} className="shrink-0 animate-spin text-muted" />}
        <span className="truncate">{s.title || "Yeni sohbet"}</span>
      </button>
      <div className="absolute right-1 hidden items-center gap-0.5 rounded-md bg-hover pl-2 group-hover:flex">
        <button onClick={() => setEditing(true)} aria-label="Yeniden adlandır" className="grid h-6 w-6 place-items-center rounded text-muted hover:text-fg">
          <Pencil size={13} />
        </button>
        <button
          onClick={() => (confirm ? onDelete() : setConfirm(true))}
          aria-label="Sil"
          className={cn("grid h-6 place-items-center rounded text-muted hover:text-red-500", confirm ? "w-auto px-1.5 text-[11px] text-red-500" : "w-6")}
        >
          {confirm ? "Sil?" : <Trash2 size={13} />}
        </button>
      </div>
    </div>
  );
}

export function Sidebar(p: Props) {
  const [q, setQ] = useState("");
  const [searching, setSearching] = useState(false);
  const [projOpen, setProjOpen] = useState(true);
  const [recentsOpen, setRecentsOpen] = useState(true);
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (p.searchFocusKey > 0) {
      setSearching(true);
      setTimeout(() => input.current?.focus(), 30);
    }
  }, [p.searchFocusKey]);

  const projects = useMemo(() => {
    const m = new Map<string, number>();
    p.sessions.forEach((s) => m.set(s.cwd, (m.get(s.cwd) ?? 0) + 1));
    return [...m.entries()].map(([cwd, n]) => ({ cwd, n }));
  }, [p.sessions]);

  const groups = useMemo(() => {
    const term = q.trim().toLowerCase();
    const list = p.sessions.filter(
      (s) => (!p.projectFilter || s.cwd === p.projectFilter) && (!term || s.title.toLowerCase().includes(term) || s.cwd.toLowerCase().includes(term)),
    );
    const out: { label: string; items: SessionInfo[] }[] = [];
    for (const s of list) {
      const label = groupLabel(s.updated);
      const g = out.find((x) => x.label === label);
      if (g) g.items.push(s);
      else out.push({ label, items: [s] });
    }
    return out;
  }, [p.sessions, q, p.projectFilter]);

  return (
    <aside
      className={cn(
        "flex h-full shrink-0 flex-col overflow-hidden transition-[width] duration-300 ease-[var(--ease-smooth)]",
        p.open ? "w-[290px]" : "w-0",
      )}
    >
      <div className="flex min-h-0 w-[290px] flex-1 flex-col px-2.5 pt-1">
        <button onClick={p.onNew} className={cn(nav, "bg-hover/70 font-medium")}>
          <Plus size={18} /> Yeni sohbet
        </button>
        {searching ? (
          <div className="relative mt-0.5">
            <Search size={16} className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-muted" />
            <input
              ref={input}
              value={q}
              onChange={(e) => setQ(e.target.value)}
              placeholder="Sohbetlerde ara"
              onKeyDown={(e) => e.key === "Escape" && (setQ(""), setSearching(false))}
              className="h-9 w-full rounded-lg bg-bg pl-10 pr-8 text-[14px] outline-none ring-1 ring-line focus:ring-fg/30"
            />
            <button onClick={() => (setQ(""), setSearching(false))} aria-label="Aramayı kapat" className="absolute right-2 top-1/2 -translate-y-1/2 text-muted hover:text-fg">
              <X size={15} />
            </button>
          </div>
        ) : (
          <button onClick={() => setSearching(true)} className={nav}>
            <Search size={18} /> Ara <span className="ml-auto text-[11px] text-muted">Ctrl K</span>
          </button>
        )}

        <div className="mt-4 min-h-0 flex-1 overflow-y-auto pb-3">
          {projects.length > 0 && (
            <>
              <button onClick={() => setProjOpen((o) => !o)} className="flex w-full items-center gap-1 px-3 pb-1 text-[12px] font-medium text-muted hover:text-fg">
                Projeler <ChevronDown size={13} className={cn("transition-transform", !projOpen && "-rotate-90")} />
              </button>
              {projOpen && (
                <div className="mb-4">
                  {projects.map((pr) => (
                    <button
                      key={pr.cwd}
                      onClick={() => p.onFilterProject(p.projectFilter === pr.cwd ? null : pr.cwd)}
                      title={pr.cwd}
                      className={cn("flex h-8 w-full items-center gap-2.5 rounded-lg px-3 text-left text-[13.5px] transition-colors hover:bg-hover", p.projectFilter === pr.cwd && "bg-hover")}
                    >
                      <Folder size={15} className="shrink-0 text-muted" />
                      <span className="min-w-0 flex-1 truncate">{baseName(pr.cwd)}</span>
                      <span className="text-[11.5px] text-muted">{pr.n}</span>
                    </button>
                  ))}
                </div>
              )}
            </>
          )}

          <button onClick={() => setRecentsOpen((o) => !o)} className="flex w-full items-center gap-1 px-3 pb-1 text-[12px] font-medium text-muted hover:text-fg">
            Son sohbetler <ChevronDown size={13} className={cn("transition-transform", !recentsOpen && "-rotate-90")} />
          </button>
          {recentsOpen &&
            (groups.length === 0 ? (
              <div className="px-3 py-6 text-center text-[13px] text-muted">{q || p.projectFilter ? "Eşleşen sohbet yok" : "Henüz sohbet yok"}</div>
            ) : (
              groups.map((g) => (
                <div key={g.label} className="mb-2">
                  <div className="px-3 pb-0.5 pt-1.5 text-[11px] text-muted/80">{g.label}</div>
                  {g.items.map((s) => (
                    <Row
                      key={s.id}
                      s={s}
                      active={s.id === p.activeId}
                      running={p.runningIds.has(s.id)}
                      onSelect={() => p.onSelect(s.id)}
                      onDelete={() => p.onDelete(s.id)}
                      onRename={(t) => p.onRename(s.id, t)}
                    />
                  ))}
                </div>
              ))
            ))}
        </div>
      </div>

      <div className="flex w-[290px] items-center gap-2.5 border-t border-line px-3.5 py-3">
        <div className="grid h-7 w-7 place-items-center rounded-full bg-ink text-[12px] font-semibold text-ink-fg">{(p.userName || "S").charAt(0).toUpperCase()}</div>
        <div className="min-w-0 flex-1 leading-tight">
          <div className="truncate text-[13.5px]">{p.userName || "Misafir"}</div>
          <div className="truncate text-[11.5px] text-muted">{p.providerLabel}</div>
        </div>
        <button onClick={p.onSettings} aria-label="Ayarlar" title="Ayarlar (Ctrl+,)" className="grid h-8 w-8 place-items-center rounded-lg text-muted transition-colors hover:bg-hover hover:text-fg">
          <SettingsIcon size={17} />
        </button>
      </div>
    </aside>
  );
}
