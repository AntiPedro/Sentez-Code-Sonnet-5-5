import { memo, useEffect, useRef, useState } from "react";
import {
  AlertCircle,
  Check,
  ChevronRight,
  CircleDashed,
  FilePen,
  FilePlus,
  FileText,
  Folder,
  Globe,
  ListChecks,
  Loader2,
  Search,
  ShieldQuestion,
  Terminal,
  X,
} from "lucide-react";
import type { Block, Todo } from "../lib/types";
import { Markdown } from "./Markdown";
import { Logo } from "./ui";
import { cn } from "../utils/cn";

type ToolBlock = Extract<Block, { k: "tool" }>;

const ICONS: Record<string, typeof Terminal> = {
  read_file: FileText,
  write_file: FilePlus,
  edit_file: FilePen,
  list_dir: Folder,
  glob: Search,
  grep: Search,
  bash: Terminal,
  web_fetch: Globe,
  web_search: Globe,
  todo_write: ListChecks,
};

export function DiffText({ text, className }: { text: string; className?: string }) {
  return (
    <pre className={cn("selectable overflow-x-auto font-mono text-[12px] leading-[1.6]", className)}>
      {text.split("\n").map((l, i) => {
        const add = /^\+(\s|$)/.test(l);
        const del = /^-(\s|$)/.test(l);
        return (
          <div
            key={i}
            className={cn(
              "whitespace-pre px-3.5",
              add && "bg-[color-mix(in_srgb,var(--c-add)_14%,transparent)] text-add",
              del && "bg-[color-mix(in_srgb,var(--c-del)_14%,transparent)] text-del",
              !add && !del && "text-muted",
            )}
            style={add ? { color: "var(--c-add)" } : del ? { color: "var(--c-del)" } : undefined}
          >
            {l || " "}
          </div>
        );
      })}
    </pre>
  );
}

export function TodoList({ todos }: { todos: Todo[] }) {
  return (
    <ul className="space-y-1.5 px-3.5 py-3 text-[13px]">
      {todos.map((t, i) => (
        <li key={i} className="flex items-start gap-2.5">
          {t.status === "completed" ? (
            <Check size={15} className="mt-0.5 shrink-0" />
          ) : t.status === "in_progress" ? (
            <Loader2 size={15} className="mt-0.5 shrink-0 animate-spin" />
          ) : (
            <CircleDashed size={15} className="mt-0.5 shrink-0 text-muted" />
          )}
          <span className={cn(t.status === "completed" && "text-muted line-through")}>{t.content}</span>
        </li>
      ))}
    </ul>
  );
}

const ToolCard = memo(function ToolCard({ b }: { b: ToolBlock }) {
  const hasBody = !!b.output || !!b.todos?.length;
  const [open, setOpen] = useState(b.kind === "diff" || b.kind === "todos" || b.isError);
  useEffect(() => {
    if (b.kind === "diff" || b.kind === "todos" || b.isError) setOpen(true);
  }, [b.kind, b.isError]);

  const Icon = ICONS[b.name] ?? Terminal;
  const m = /^([^(]+)\((.*)\)$/s.exec(b.title);
  const label = m ? m[1] : b.title;
  const arg = m ? m[2] : "";

  return (
    <div className="animate-fade-up overflow-hidden rounded-xl border border-line bg-surface/40">
      <button
        type="button"
        onClick={() => hasBody && setOpen((o) => !o)}
        className={cn("flex w-full items-center gap-2.5 px-3 py-2 text-left", hasBody && "hover:bg-hover/50")}
      >
        <span className="grid h-5 w-5 shrink-0 place-items-center text-muted">
          <Icon size={15} />
        </span>
        <span className="text-[13px] font-medium">{label}</span>
        {arg && <span className="min-w-0 flex-1 truncate font-mono text-[12px] text-muted">{arg}</span>}
        {!arg && <span className="flex-1" />}
        {b.status === "run" && <Loader2 size={14} className="shrink-0 animate-spin text-muted" />}
        {b.status === "wait" && <ShieldQuestion size={15} className="animate-pulse-dot shrink-0" />}
        {b.status === "done" && (b.isError ? <X size={15} className="shrink-0 text-red-500" /> : <Check size={15} className="shrink-0 text-muted" />)}
        {hasBody && <ChevronRight size={14} className={cn("shrink-0 text-muted transition-transform", open && "rotate-90")} />}
      </button>
      {open && hasBody && (
        <div className="max-h-80 overflow-y-auto border-t border-line bg-bg/40">
          {b.kind === "todos" && b.todos ? (
            <TodoList todos={b.todos} />
          ) : b.kind === "diff" ? (
            <DiffText text={b.output} className="py-2" />
          ) : (
            <pre className={cn("selectable whitespace-pre-wrap break-words px-3.5 py-2.5 font-mono text-[12px] leading-[1.6]", b.isError ? "text-red-500" : "text-muted")}>
              {b.output}
            </pre>
          )}
        </div>
      )}
    </div>
  );
});

function Think({ text, live }: { text: string; live: boolean }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="animate-fade-in">
      <button onClick={() => setOpen((o) => !o)} className="group flex items-center gap-1.5 text-[13px] text-muted transition-colors hover:text-fg">
        <ChevronRight size={14} className={cn("transition-transform", open && "rotate-90")} />
        <span className={cn(live && "shimmer-text")}>{live ? "Düşünüyor…" : "Düşündü"}</span>
      </button>
      {open && (
        <div className="selectable mt-1.5 max-h-64 overflow-y-auto whitespace-pre-wrap border-l-2 border-line pl-3.5 text-[13px] italic leading-relaxed text-muted">
          {text}
        </div>
      )}
    </div>
  );
}

function Working({ since }: { since: number }) {
  const [, tick] = useState(0);
  useEffect(() => {
    const t = setInterval(() => tick((n) => n + 1), 1000);
    return () => clearInterval(t);
  }, []);
  const s = since ? Math.max(0, Math.floor((Date.now() - since) / 1000)) : 0;
  return (
    <div className="flex items-center gap-2 text-[13px] text-muted">
      <Logo size={16} spin className="text-fg" />
      <span className="shimmer-text">Çalışıyor…</span>
      {s > 0 && <span className="tabular-nums">{s}sn</span>}
    </div>
  );
}

export function Messages({ blocks, running, startedAt }: { blocks: Block[]; running: boolean; startedAt: number }) {
  const scroller = useRef<HTMLDivElement>(null);
  const stick = useRef(true);

  useEffect(() => {
    const el = scroller.current;
    if (el && stick.current) el.scrollTop = el.scrollHeight;
  });

  const last = blocks[blocks.length - 1];
  const showWorking = running && (!last || last.k === "user" || (last.k === "tool" && last.status === "done") || last.k === "notice");

  return (
    <div
      ref={scroller}
      className="min-h-0 flex-1 overflow-y-auto"
      onScroll={(e) => {
        const el = e.currentTarget;
        stick.current = el.scrollHeight - el.scrollTop - el.clientHeight < 80;
      }}
    >
      <div className="mx-auto flex w-full max-w-3xl flex-col gap-4 px-5 pb-8 pt-6">
        {blocks.map((b, i) => {
          const isLast = i === blocks.length - 1;
          switch (b.k) {
            case "user":
              return (
                <div key={i} className="animate-fade-up flex justify-end pt-2">
                  <div className="selectable max-w-[85%] whitespace-pre-wrap break-words rounded-2xl bg-surface px-4 py-2.5 text-[14.5px] leading-relaxed">
                    {b.text}
                  </div>
                </div>
              );
            case "text":
              return <Markdown key={i} text={b.text} streaming={running && isLast} />;
            case "think":
              return <Think key={i} text={b.text} live={running && isLast} />;
            case "tool":
              return <ToolCard key={b.id + i} b={b} />;
            case "notice":
              return (
                <div key={i} className="text-center text-[12.5px] text-muted">
                  {b.text}
                </div>
              );
            case "error":
              return (
                <div key={i} className="animate-fade-up flex items-start gap-2.5 rounded-xl border border-red-500/30 bg-red-500/10 px-3.5 py-3 text-[13px] text-red-500">
                  <AlertCircle size={16} className="mt-0.5 shrink-0" />
                  <span className="selectable whitespace-pre-wrap break-words">{b.text}</span>
                </div>
              );
          }
        })}
        {showWorking && <Working since={startedAt} />}
      </div>
    </div>
  );
}
