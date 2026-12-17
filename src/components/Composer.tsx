import { useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowUp,
  Check,
  ChevronDown,
  FolderOpen,
  Folder,
  Plus,
  Settings as SettingsIcon,
  ShieldCheck,
  Square,
  Sparkles,
  PanelRight,
  SquarePen,
} from "lucide-react";
import type { Cfg, Effort, ModelInfo, PermMode, PermReq } from "../lib/types";
import { baseName } from "../lib/utils";
import { cn } from "../utils/cn";
import { DiffText } from "./Messages";
import { Menu, menuItem, Segmented } from "./ui";

export const MODE_LABEL: Record<PermMode, string> = { ask: "Sor", "auto-edit": "Otomatik düzenle", plan: "Plan", yolo: "Serbest" };
const MODE_DESC: Record<PermMode, string> = {
  ask: "Dosya yazma ve komutlar için onay ister",
  "auto-edit": "Düzenlemeleri otomatik kabul eder, komutlar için sorar",
  plan: "Yalnızca okur; değişiklik yapmaz",
  yolo: "Hiçbir şey sormaz — dikkatli kullan",
};
export const EFFORT_LABEL: Record<Effort, string> = { low: "Düşük", medium: "Orta", high: "Yüksek" };

const SLASH = [
  { cmd: "/yeni", desc: "Yeni sohbet başlat" },
  { cmd: "/ayarlar", desc: "Ayarları aç" },
  { cmd: "/dosyalar", desc: "Dosya panelini aç / kapat" },
  { cmd: "/izin", desc: "İzin modunu değiştir" },
  { cmd: "/tema", desc: "Açık / koyu temayı değiştir" },
  { cmd: "/durdur", desc: "Çalışan ajanı durdur" },
];

function PermissionCard({ perm, onReply }: { perm: PermReq; onReply: (d: "yes" | "always" | "no") => void }) {
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLTextAreaElement && e.target.value) return;
      if (e.key === "1") onReply("yes");
      if (e.key === "2") onReply("always");
      if (e.key === "3" || e.key === "Escape") onReply("no");
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onReply]);

  return (
    <div className="animate-pop mb-3 overflow-hidden rounded-2xl border border-line bg-panel shadow-[var(--c-shadow)]">
      <div className="flex items-center gap-2.5 px-4 pt-3.5">
        <ShieldCheck size={17} />
        <div className="text-[13.5px] font-medium">Sentez bu işlemi yapmak istiyor</div>
      </div>
      <div className="px-4 pb-3 pt-2 font-mono text-[12.5px] text-muted">{perm.title}</div>
      {perm.detail && (
        <div className="max-h-48 overflow-y-auto border-y border-line bg-bg/50 py-2">
          <DiffText text={perm.detail} />
        </div>
      )}
      <div className="flex flex-wrap items-center gap-2 p-3">
        <button onClick={() => onReply("yes")} className="rounded-xl bg-ink px-4 py-2 text-[13px] font-medium text-ink-fg transition-opacity hover:opacity-85">
          Evet <span className="ml-1 opacity-50">1</span>
        </button>
        <button onClick={() => onReply("always")} className="rounded-xl bg-surface px-4 py-2 text-[13px] transition-colors hover:bg-hover">
          Bu oturumda hep <span className="ml-1 opacity-50">2</span>
        </button>
        <button onClick={() => onReply("no")} className="rounded-xl px-4 py-2 text-[13px] text-muted transition-colors hover:bg-hover hover:text-fg">
          Hayır <span className="ml-1 opacity-50">3</span>
        </button>
      </div>
    </div>
  );
}

type Props = {
  cfg: Cfg;
  models: ModelInfo[];
  cwd: string;
  projects: string[];
  running: boolean;
  perm: PermReq | null;
  autoFocusKey: string;
  disabled?: boolean;
  onSend: (text: string) => void;
  onStop: () => void;
  onReply: (d: "yes" | "always" | "no") => void;
  onCfg: (patch: Partial<Cfg>) => void;
  onPickFolder: () => void;
  onChooseProject: (p: string) => void;
  onSlash: (cmd: string) => void;
  onSettings: () => void;
  onToggleFiles: () => void;
};

export function Composer(p: Props) {
  const [text, setText] = useState("");
  const ta = useRef<HTMLTextAreaElement>(null);
  const histRef = useRef<string[]>([]);
  const histIdx = useRef(-1);

  useEffect(() => {
    ta.current?.focus();
  }, [p.autoFocusKey]);

  useEffect(() => {
    const el = ta.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 260)}px`;
  }, [text]);

  const slash = useMemo(() => (/^\/\S*$/.test(text) ? SLASH.filter((s) => s.cmd.startsWith(text.toLowerCase())) : []), [text]);
  const [slashIdx, setSlashIdx] = useState(0);
  useEffect(() => setSlashIdx(0), [text]);

  const model = p.models.find((m) => m.id === p.cfg.model);
  const canSend = text.trim().length > 0 && !p.running && !p.disabled;

  const submit = () => {
    const t = text.trim();
    if (!t) return;
    if (t.startsWith("/") && SLASH.some((s) => s.cmd === t.toLowerCase())) {
      p.onSlash(t.toLowerCase());
      setText("");
      return;
    }
    if (p.running || p.disabled) return;
    histRef.current.unshift(t);
    histIdx.current = -1;
    p.onSend(t);
    setText("");
  };

  const grouped = useMemo(() => {
    const g: Record<string, ModelInfo[]> = {};
    p.models.forEach((m) => (g[m.series] ??= []).push(m));
    return Object.entries(g);
  }, [p.models]);

  const chip = "flex items-center gap-1.5 rounded-lg px-2 py-1 text-[13px] text-muted transition-colors hover:bg-hover hover:text-fg";
  const modes: PermMode[] = ["ask", "auto-edit", "plan", "yolo"];

  return (
    <div className="mx-auto w-full max-w-3xl px-5 pb-4">
      {p.perm && <PermissionCard perm={p.perm} onReply={p.onReply} />}

      <div className="relative">
        {slash.length > 0 && (
          <div className="animate-pop absolute bottom-full z-40 mb-2 w-full overflow-hidden rounded-2xl border border-line bg-panel p-1.5 shadow-[var(--c-shadow)]">
            {slash.map((s, i) => (
              <button
                key={s.cmd}
                onMouseEnter={() => setSlashIdx(i)}
                onClick={() => {
                  p.onSlash(s.cmd);
                  setText("");
                }}
                className={cn(menuItem, i === slashIdx && "bg-hover")}
              >
                <span className="font-mono">{s.cmd}</span>
                <span className="text-muted">{s.desc}</span>
              </button>
            ))}
          </div>
        )}

        <div className="rounded-[22px] border border-line bg-surface/70 transition-colors focus-within:border-muted/50">
          <textarea
            ref={ta}
            value={text}
            rows={1}
            onChange={(e) => setText(e.target.value)}
            placeholder={p.running ? "Ajan çalışıyor… (durdurmak için ■)" : "Sentez'e bir görev ver — komutlar için / yaz"}
            className="selectable block max-h-[260px] w-full resize-none bg-transparent px-5 pb-1 pt-4 text-[15px] leading-relaxed outline-none placeholder:text-muted"
            onKeyDown={(e) => {
              if (slash.length > 0) {
                if (e.key === "ArrowDown") (e.preventDefault(), setSlashIdx((i) => (i + 1) % slash.length));
                if (e.key === "ArrowUp") (e.preventDefault(), setSlashIdx((i) => (i - 1 + slash.length) % slash.length));
                if (e.key === "Tab" || (e.key === "Enter" && !e.shiftKey && text !== slash[slashIdx].cmd)) {
                  e.preventDefault();
                  setText(slash[slashIdx].cmd);
                  return;
                }
              }
              if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
                e.preventDefault();
                submit();
              } else if (e.key === "ArrowUp" && !text && histRef.current.length) {
                e.preventDefault();
                histIdx.current = Math.min(histIdx.current + 1, histRef.current.length - 1);
                setText(histRef.current[histIdx.current]);
              } else if (e.key === "Escape" && p.running) {
                p.onStop();
              }
            }}
          />
          <div className="flex items-center justify-between px-3 pb-3 pt-1">
            <Menu
              up
              width="w-60"
              trigger={(open, toggle) => (
                <button
                  onClick={toggle}
                  aria-label="Daha fazla"
                  className={cn("grid h-8 w-8 place-items-center rounded-full text-muted transition-colors hover:bg-hover hover:text-fg", open && "bg-hover text-fg")}
                >
                  <Plus size={19} />
                </button>
              )}
            >
              {(close) => (
                <>
                  <button className={menuItem} onClick={() => (close(), p.onPickFolder())}>
                    <FolderOpen size={15} className="text-muted" /> Proje klasörü seç…
                  </button>
                  <button className={menuItem} onClick={() => (close(), p.onSlash("/yeni"))}>
                    <SquarePen size={15} className="text-muted" /> Yeni sohbet
                  </button>
                  <button className={menuItem} onClick={() => (close(), p.onToggleFiles())}>
                    <PanelRight size={15} className="text-muted" /> Dosya paneli
                  </button>
                  <button className={menuItem} onClick={() => (close(), p.onSettings())}>
                    <SettingsIcon size={15} className="text-muted" /> Ayarlar
                  </button>
                </>
              )}
            </Menu>

            {p.running ? (
              <button
                onClick={p.onStop}
                aria-label="Durdur"
                title="Durdur (Esc)"
                className="grid h-9 w-9 place-items-center rounded-full bg-ink text-ink-fg transition-opacity hover:opacity-85"
              >
                <Square size={13} fill="currentColor" />
              </button>
            ) : (
              <button
                onClick={submit}
                disabled={!canSend}
                aria-label="Gönder"
                className="grid h-9 w-9 place-items-center rounded-full bg-ink text-ink-fg transition-all hover:opacity-85 disabled:bg-hover disabled:text-muted disabled:opacity-100"
              >
                <ArrowUp size={18} />
              </button>
            )}
          </div>
        </div>
      </div>

      <div className="mt-2 flex items-center justify-between px-1">
        {/* Proje seçici */}
        <Menu
          up
          width="w-80"
          trigger={(open, toggle) => (
            <button onClick={toggle} className={cn(chip, open && "bg-hover text-fg")} title={p.cwd}>
              <Folder size={14} />
              <span className="max-w-[220px] truncate">{p.cwd ? baseName(p.cwd) : "Proje seç"}</span>
              <ChevronDown size={13} />
            </button>
          )}
        >
          {(close) => (
            <>
              {p.projects.length > 0 && <div className="px-2.5 pb-1 pt-1.5 text-[11px] uppercase tracking-wide text-muted">Son projeler</div>}
              {p.projects.map((pr) => (
                <button key={pr} className={menuItem} onClick={() => (close(), p.onChooseProject(pr))}>
                  <Folder size={15} className="shrink-0 text-muted" />
                  <span className="min-w-0 flex-1">
                    <span className="block truncate">{baseName(pr)}</span>
                    <span className="block truncate text-[11.5px] text-muted">{pr}</span>
                  </span>
                  {pr === p.cwd && <Check size={14} />}
                </button>
              ))}
              {p.projects.length > 0 && <div className="my-1 border-t border-line" />}
              <button className={menuItem} onClick={() => (close(), p.onPickFolder())}>
                <FolderOpen size={15} className="text-muted" /> Klasör seç…
              </button>
            </>
          )}
        </Menu>

        <div className="flex items-center gap-1">
          {/* Model + çaba */}
          <Menu
            up
            align="right"
            width="w-80"
            trigger={(open, toggle) => (
              <button onClick={toggle} className={cn(chip, open && "bg-hover text-fg")}>
                <span className="text-fg">{model?.name ?? p.cfg.model}</span>
                {model?.thinks && <span>{EFFORT_LABEL[p.cfg.effort]}</span>}
              </button>
            )}
          >
            {() => (
              <>
                {grouped.map(([series, list]) => (
                  <div key={series}>
                    <div className="px-2.5 pb-1 pt-2 text-[11px] uppercase tracking-wide text-muted">{series}</div>
                    {list.map((m) => (
                      <button key={m.id} className={menuItem} onClick={() => p.onCfg({ model: m.id })}>
                        <Sparkles size={14} className={cn("shrink-0", m.thinks ? "text-fg" : "text-muted")} />
                        <span className="min-w-0 flex-1">
                          <span className="block">{m.name}</span>
                          <span className="block truncate text-[11.5px] text-muted">{m.desc}</span>
                        </span>
                        {m.id === p.cfg.model && <Check size={14} />}
                      </button>
                    ))}
                  </div>
                ))}
                <div className="mt-1.5 border-t border-line px-1 pt-2.5">
                  <div className="px-1.5 pb-1.5 text-[11px] uppercase tracking-wide text-muted">Çaba {model && !model.thinks && "(yalnızca muhakeme modelleri)"}</div>
                  <Segmented<Effort>
                    value={p.cfg.effort}
                    onChange={(v) => p.onCfg({ effort: v })}
                    options={[
                      { id: "low", label: "Düşük" },
                      { id: "medium", label: "Orta" },
                      { id: "high", label: "Yüksek" },
                    ]}
                  />
                </div>
              </>
            )}
          </Menu>

          {/* İzin modu */}
          <Menu
            up
            align="right"
            width="w-72"
            trigger={(open, toggle) => (
              <button onClick={toggle} className={cn(chip, open && "bg-hover text-fg", p.cfg.perm_mode === "yolo" && "text-red-500")}>
                {MODE_LABEL[p.cfg.perm_mode]}
              </button>
            )}
          >
            {(close) =>
              modes.map((m) => (
                <button key={m} className={menuItem} onClick={() => (close(), p.onCfg({ perm_mode: m }))}>
                  <span className="min-w-0 flex-1">
                    <span className="block">{MODE_LABEL[m]}</span>
                    <span className="block text-[11.5px] text-muted">{MODE_DESC[m]}</span>
                  </span>
                  {m === p.cfg.perm_mode && <Check size={14} />}
                </button>
              ))
            }
          </Menu>
        </div>
      </div>
    </div>
  );
}
