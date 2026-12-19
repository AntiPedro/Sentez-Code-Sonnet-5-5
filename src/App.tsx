import { useCallback, useEffect, useMemo, useReducer, useRef, useState } from "react";
import { Bug, FileSearch, FlaskConical, KeyRound } from "lucide-react";
import { api, isTauri, onAgentEvent, pickFolder } from "./lib/bridge";
import { emptyChat, reducer, type State } from "./lib/store";
import type { Cfg, ModelInfo, PermMode, SessionInfo } from "./lib/types";
import { loadJSON, saveJSON } from "./lib/utils";
import { Composer } from "./components/Composer";
import { FilesPanel } from "./components/FilesPanel";
import { Messages } from "./components/Messages";
import { SettingsModal, type Theme } from "./components/SettingsModal";
import { Sidebar } from "./components/Sidebar";
import { TitleBar } from "./components/TitleBar";
import { Logo } from "./components/ui";

const MODES: PermMode[] = ["ask", "auto-edit", "plan", "yolo"];

const SUGGESTIONS = [
  { icon: FileSearch, label: "Projeyi açıkla", text: "Bu projenin yapısını ve ne yaptığını kısaca açıkla." },
  { icon: Bug, label: "Hataları bul", text: "Projede olası hataları bul ve düzeltmeyi öner." },
  { icon: FlaskConical, label: "Testleri çalıştır", text: "Testleri çalıştır ve başarısız olanları düzelt." },
];

export default function App() {
  const [cfg, setCfg] = useState<Cfg | null>(null);
  const [models, setModels] = useState<ModelInfo[]>([]);
  const [sessions, setSessions] = useState<SessionInfo[]>([]);
  const [active, setActive] = useState<SessionInfo | null>(null);
  const [draftCwd, setDraftCwd] = useState("");
  const [chats, dispatch] = useReducer(reducer, {} as State);
  const [sidebarOpen, setSidebarOpen] = useState(() => loadJSON("sentez-sidebar", window.innerWidth > 820));
  const [filesOpen, setFilesOpen] = useState(() => loadJSON("sentez-files", false));
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [theme, setTheme] = useState<Theme>(() => loadJSON<Theme>("sentez-theme", "light"));
  const [projectFilter, setProjectFilter] = useState<string | null>(null);
  const [searchKey, setSearchKey] = useState(0);
  const [focusKey, setFocusKey] = useState(0);
  const [recent, setRecent] = useState<string[]>(() => loadJSON("sentez-recent", []));
  const [filesRefresh, setFilesRefresh] = useState(0);
  const [branch, setBranch] = useState<string | undefined>();

  const saves = useRef(Promise.resolve());
  const revision = useRef(0);
  const activeRef = useRef(active);
  activeRef.current = active;

  /* ───────── tema ───────── */
  useEffect(() => {
    const apply = () => {
      const dark = theme === "dark" || (theme === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches);
      document.documentElement.classList.toggle("dark", dark);
    };
    apply();
    saveJSON("sentez-theme", theme);
    if (theme !== "system") return;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    mq.addEventListener("change", apply);
    return () => mq.removeEventListener("change", apply);
  }, [theme]);

  useEffect(() => saveJSON("sentez-sidebar", sidebarOpen), [sidebarOpen]);
  useEffect(() => saveJSON("sentez-files", filesOpen), [filesOpen]);

  const refreshSessions = useCallback(() => {
    api
      .listSessions()
      .then((list) => {
        setSessions(list);
        setActive((a) => {
          const f = a && list.find((s) => s.id === a.id);
          return a && f && f.title !== a.title ? { ...a, title: f.title } : a;
        });
      })
      .catch(() => {});
  }, []);

  /* ───────── açılış ───────── */
  useEffect(() => {
    let cancelled = false;
    let off: (() => void) | null = null;
    (async () => {
      const [c, m, s, home] = await Promise.all([api.getConfig(), api.listModels(), api.listSessions(), api.homeDir()]);
      if (cancelled) return;
      setCfg(c);
      setModels(m);
      setSessions(s);
      setDraftCwd(loadJSON<string | null>("sentez-cwd", null) ?? s[0]?.cwd ?? home);
      const un = await onAgentEvent((ev) => {
        dispatch({ type: "ev", ev });
        if (ev.type === "idle") {
          if (Array.isArray(ev.sessions) && ev.sessions.length) setSessions(ev.sessions);
          else refreshSessions();
          setFilesRefresh((n) => n + 1);
        }
      });
      if (cancelled) un();
      else off = un;
    })();
    return () => {
      cancelled = true;
      off?.();
    };
  }, [refreshSessions]);

  const chat = (active && chats[active.id]) || emptyChat();
  const curCwd = active?.cwd ?? draftCwd;
  const runningIds = useMemo(
    () =>
      new Set(
        Object.entries(chats)
          .filter(([, c]) => c.running)
          .map(([id]) => id),
      ),
    [chats],
  );
  const showWelcome = !active || chat.blocks.length === 0;

  useEffect(() => {
    if (!curCwd) return;
    api
      .gitStatus(curCwd)
      .then((g) => setBranch(g?.branch))
      .catch(() => setBranch(undefined));
  }, [curCwd, filesRefresh]);

  const projects = useMemo(() => {
    const all = [...recent, ...sessions.map((s) => s.cwd)];
    return [...new Set(all)].slice(0, 8);
  }, [recent, sessions]);

  const rememberProject = (cwd: string) => {
    saveJSON("sentez-cwd", cwd);
    setRecent((r) => {
      const n = [cwd, ...r.filter((x) => x !== cwd)].slice(0, 10);
      saveJSON("sentez-recent", n);
      return n;
    });
  };

  /* ───────── eylemler ───────── */
  const newChat = useCallback(() => {
    setActive(null);
    setFocusKey((k) => k + 1);
  }, []);

  const select = async (id: string) => {
    try {
      const r = await api.openSession(id);
      dispatch({ type: "load", sid: id, blocks: r.blocks, running: r.running, tokensIn: r.info.tokensIn, tokensOut: r.info.tokensOut });
      setActive(r.info);
      setDraftCwd(r.info.cwd);
      setFocusKey((k) => k + 1);
    } catch {
      refreshSessions();
    }
  };

  const failWith = (sid: string, message: string) => {
    dispatch({ type: "ev", ev: { sid, type: "error", message } });
    dispatch({ type: "ev", ev: { sid, type: "idle" } });
  };

  const send = async (text: string) => {
    let s = active;
    try {
      if (!s) {
        s = await api.newSession(draftCwd);
        setActive(s);
      }
    } catch (e) {
      alert(String(e));
      return;
    }
    dispatch({ type: "user", sid: s.id, text });
    rememberProject(s.cwd);
    try {
      await saves.current;
      await api.send(s.id, text);
      refreshSessions();
    } catch (e) {
      failWith(s.id, String(e));
    }
  };

  const chooseProject = async (path: string) => {
    setDraftCwd(path);
    rememberProject(path);
    if (!active) return;
    if (chat.blocks.length === 0) {
      try {
        setActive(await api.setCwd(active.id, path));
      } catch {
        setActive(null);
      }
    } else {
      setActive(null);
    }
  };

  const pick = async () => {
    const p = await pickFolder();
    if (p) {
      await chooseProject(p);
      if (!isTauri) {
        setFilesOpen(true);
        if (innerWidth <= 820) setSidebarOpen(false);
      }
    }
  };

  const patchCfg = (patch: Partial<Cfg>) => {
    if (!cfg) return;
    const next = { ...cfg, ...patch };
    const id = ++revision.current;
    setCfg(next);
    saves.current = saves.current.then(async () => {
      try {
        const saved = await api.saveConfig(next);
        if (revision.current === id) setCfg(saved);
      } catch {
        if (revision.current === id) {
          setCfg(await api.getConfig().catch(() => cfg));
          alert("Ayarlar kaydedilemedi.");
        }
      }
    });
  };

  const stop = () => active && api.stop(active.id);

  const slash = (cmd: string) => {
    switch (cmd) {
      case "/yeni":
        return newChat();
      case "/ayarlar":
        return setSettingsOpen(true);
      case "/dosyalar":
        return setFilesOpen((o) => !o);
      case "/izin":
        return cfg && patchCfg({ perm_mode: MODES[(MODES.indexOf(cfg.perm_mode) + 1) % MODES.length] });
      case "/tema":
        return setTheme((t) => (t === "dark" ? "light" : "dark"));
      case "/durdur":
        return void stop();
    }
  };

  /* ───────── kısayollar ───────── */
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey)) return;
      const k = e.key.toLowerCase();
      if (k === "n") (e.preventDefault(), newChat());
      else if (k === "k") (e.preventDefault(), setSidebarOpen(true), setSearchKey((n) => n + 1));
      else if (k === "b") (e.preventDefault(), setSidebarOpen((o) => !o));
      else if (k === ",") (e.preventDefault(), setSettingsOpen(true));
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [newChat]);

  if (!cfg) {
    return (
      <div className="grid h-full place-items-center bg-bg text-muted">
        <Logo size={28} spin className="text-fg" />
      </div>
    );
  }

  const composer = (
    <Composer
      cfg={cfg}
      models={models}
      cwd={curCwd}
      projects={projects}
      running={chat.running}
      perm={chat.perm}
      autoFocusKey={`${active?.id ?? "new"}-${focusKey}`}
      onSend={send}
      onStop={stop}
      onReply={(d) => active && chat.perm && api.reply(active.id, chat.perm.id, d).catch(() => {})}
      onCfg={patchCfg}
      onPickFolder={pick}
      onChooseProject={chooseProject}
      onSlash={slash}
      onSettings={() => setSettingsOpen(true)}
      onToggleFiles={() => setFilesOpen((o) => !o)}
    />
  );

  return (
    <div className="flex h-full flex-col bg-side">
      <div className="flex min-h-0 flex-1">
        {sidebarOpen && (
          <button className="fixed inset-0 z-40 bg-black/20 min-[821px]:hidden" aria-label="Kapat" onClick={() => setSidebarOpen(false)} />
        )}
        <Sidebar
          onCollapse={() => setSidebarOpen(false)}
          onFolder={pick}
          onFiles={() => setFilesOpen((o) => !o)}
          open={sidebarOpen}
          sessions={sessions}
          activeId={active?.id ?? null}
          runningIds={runningIds}
          projectFilter={projectFilter}
          searchFocusKey={searchKey}
          userName={cfg.user_name}
          providerLabel={cfg.provider === "nvidia" ? "NVIDIA NIM" : "Sentez API"}
          onNew={() => {
            newChat();
            if (innerWidth <= 820) setSidebarOpen(false);
          }}
          onSelect={(id) => {
            select(id);
            if (innerWidth <= 820) setSidebarOpen(false);
          }}
          onDelete={async (id) => {
            await api.deleteSession(id).catch(() => {});
            dispatch({ type: "drop", sid: id });
            if (active?.id === id) setActive(null);
            refreshSessions();
          }}
          onRename={(id, title) => {
            api.renameSession(id, title).then(refreshSessions);
          }}
          onFilterProject={setProjectFilter}
          onSettings={() => setSettingsOpen(true)}
        />

        <div className="flex min-w-0 flex-1 overflow-hidden bg-bg">
          <main className="flex min-w-0 flex-1 flex-col">
            <TitleBar
              cwd={curCwd}
              projects={projects}
              onPickFolder={pick}
              onChooseProject={chooseProject}
              onTheme={() => slash("/tema")}
              title={active?.title || (showWelcome ? "" : "Yeni sohbet")}
              tokens={chat.tokensIn + chat.tokensOut}
              branch={branch}
              sidebarOpen={sidebarOpen}
              filesOpen={filesOpen}
              onToggleSidebar={() => setSidebarOpen((o) => !o)}
              onToggleFiles={() => setFilesOpen((o) => !o)}
            />

            {showWelcome ? (
              <div className="flex min-h-0 flex-1 flex-col items-center justify-center overflow-y-auto pb-14">
                <div className="animate-fade-up w-full">
                  <div className="welcome">
                    <div className="mountains" aria-hidden />
                    <h1>Bugün ne inşa edelim?</h1>
                    {isTauri && !cfg.hasKey && (
                      <button onClick={() => setSettingsOpen(true)} className="mt-3 inline-flex gap-2 items-center text-muted">
                        <KeyRound size={14} />
                        API anahtarı ekle
                      </button>
                    )}
                  </div>
                  {composer}
                  <div className="mx-auto mt-2 flex max-w-3xl flex-wrap justify-center gap-2 px-5">
                    {SUGGESTIONS.map((s) => (
                      <button
                        key={s.label}
                        onClick={() => send(s.text)}
                        className="flex items-center gap-2 rounded-full border border-line px-3.5 py-2 text-[13px] text-fg/75 transition-colors hover:bg-hover hover:text-fg"
                      >
                        <s.icon size={15} /> {s.label}
                      </button>
                    ))}
                  </div>
                </div>
              </div>
            ) : (
              <>
                <Messages blocks={chat.blocks} running={chat.running} startedAt={chat.startedAt} />
                {composer}
              </>
            )}
            {showWelcome && (
              <div className="pb-4 text-center text-xs text-muted">
                {!isTauri && !cfg.hasKey ? (
                  <button className="hover:underline" onClick={() => setSettingsOpen(true)}>
                    Demo modu · API anahtarı ekle
                  </button>
                ) : (
                  "Sentez hata yapabilir. Değişiklikleri kontrol et."
                )}
              </div>
            )}
          </main>
          {filesOpen && <FilesPanel cwd={curCwd} refreshKey={filesRefresh} onClose={() => setFilesOpen(false)} />}
        </div>
      </div>

      {settingsOpen && (
        <SettingsModal cfg={cfg} models={models} theme={theme} onTheme={setTheme} onSave={patchCfg} onClose={() => setSettingsOpen(false)} />
      )}
    </div>
  );
}
