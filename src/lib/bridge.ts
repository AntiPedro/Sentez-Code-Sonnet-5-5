import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { AgentEvent, Cfg, DirEntry, GitInfo, ModelInfo, SessionInfo, Block } from "./types";

/** Tauri içinde mi (masaüstü uygulaması) yoksa düz tarayıcıda mı (demo önizleme)? */
export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

type Opened = { info: SessionInfo; blocks: Block[]; running: boolean };

/* ───────────── Gerçek arka uç: Rust (sentez-core) ───────────── */

const real = {
  getConfig: () => invoke<Cfg>("get_config"),
  saveConfig: (cfg: Cfg) => invoke<Cfg>("save_config", { cfg }),
  setMode: (mode: string) => invoke<void>("set_mode", { mode }),
  listModels: () => invoke<ModelInfo[]>("list_models"),
  newSession: (cwd: string) => invoke<SessionInfo>("new_session", { cwd }),
  listSessions: () => invoke<SessionInfo[]>("list_sessions"),
  openSession: (id: string) => invoke<Opened>("open_session", { id }),
  deleteSession: (id: string) => invoke<void>("delete_session", { id }),
  renameSession: (id: string, title: string) => invoke<void>("rename_session", { id, title }),
  setCwd: (id: string, cwd: string) => invoke<SessionInfo>("set_cwd", { id, cwd }),
  send: (id: string, text: string) => invoke<void>("send_message", { id, text }),
  stop: (id: string) => invoke<boolean>("stop_agent", { id }),
  reply: (sid: string, id: string, decision: "yes" | "always" | "no") => invoke<void>("reply_permission", { sid, id, decision }),
  listDir: (path: string) => invoke<DirEntry[]>("list_dir", { path }),
  readText: (path: string) => invoke<{ binary: boolean; content: string; truncated: boolean; size: number }>("read_text", { path }),
  homeDir: () => invoke<string>("home_dir"),
  gitStatus: (cwd: string) => invoke<GitInfo>("git_status", { cwd }),
  gitDiff: (cwd: string, path: string) => invoke<string>("git_diff", { cwd, path }),
};

export type Backend = typeof real;

/* ───────────── Demo arka uç (yalnızca tarayıcı önizlemesi) ───────────── */

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const listeners = new Set<(e: AgentEvent) => void>();
const emit = (e: AgentEvent) => listeners.forEach((l) => l(e));

const MODELS: ModelInfo[] = [
  { id: "sentez-snap-1", name: "Snap 1", series: "Snap", desc: "hızlı ve dengeli", thinks: false, nim: "" },
  { id: "sentez-snap-2", name: "Snap 2", series: "Snap", desc: "en hızlı, kompakt", thinks: false, nim: "" },
  { id: "sentez-flow-1", name: "Flow 1", series: "Flow", desc: "genel amaçlı, hızlı", thinks: false, nim: "" },
  { id: "sentez-flow-2", name: "Flow 2", series: "Flow", desc: "genel amaçlı, hızlı", thinks: false, nim: "" },
  { id: "sentez-flow-3", name: "Flow 3", series: "Flow", desc: "muhakeme eden", thinks: true, nim: "" },
  { id: "sentez-wave-1", name: "Wave 1", series: "Wave", desc: "çok modlu + muhakeme, 1M bağlam", thinks: true, nim: "" },
  { id: "sentez-wave-2", name: "Wave 2", series: "Wave", desc: "muhakeme + araç, 1M bağlam", thinks: true, nim: "" },
];

const DEMO_CWD = "~/sentez-demo";
const demoCfgKey = "sentez-code-demo-cfg";
let demoCfg: Cfg = {
  provider: "nvidia", nim_key: "", sentez_key: "", model: "sentez-wave-2", effort: "medium", perm_mode: "ask",
  max_steps: 60, user_name: "", hasKey: false, version: "0.2.0",
  ...JSON.parse(localStorage.getItem(demoCfgKey) ?? "{}"),
};
const demoSessions = new Map<string, { info: SessionInfo; blocks: Block[] }>();
const pending = new Map<string, (d: string) => void>();
const cancelled = new Set<string>();

async function stream(sid: string, text: string, delay = 12) {
  for (let i = 0; i < text.length; i += 3) {
    if (cancelled.has(sid)) return;
    emit({ sid, type: "text", delta: text.slice(i, i + 3) });
    await sleep(delay);
  }
}

async function tool(sid: string, id: string, name: string, title: string, output: string, extra: Record<string, unknown> = {}, wait = 500) {
  emit({ sid, type: "tool_start", id, name, title, args: {} });
  await sleep(wait);
  if (cancelled.has(sid)) return;
  emit({ sid, type: "tool_result", id, output, isError: false, kind: "plain", todos: [], ...extra });
}

async function demoRun(sid: string, prompt: string) {
  cancelled.delete(sid);
  const s = demoSessions.get(sid)!;
  try {
    for (const ch of "Önce proje yapısına bakıp isteği anlamam gerekiyor. Ardından ilgili dosyaları okuyup en küçük değişiklikle çözerim.") {
      if (cancelled.has(sid)) return;
      emit({ sid, type: "reasoning", delta: ch });
      await sleep(6);
    }
    await stream(sid, `**Demo modu:** bu tarayıcı önizlemesi gerçek bir model çağırmaz; gerçek ajan Rust ile yazılmış masaüstü uygulamasında çalışır. İsteğin: “${prompt.slice(0, 80)}”.\n\nProjeyi inceliyorum.\n\n`);
    await tool(sid, "c1", "todo_write", "Görevler", "[~] Projeyi incele\n[ ] Hatayı düzelt\n[ ] Derle ve doğrula", {
      kind: "todos",
      todos: [
        { content: "Projeyi incele", status: "in_progress" },
        { content: "Hatayı düzelt", status: "pending" },
        { content: "Derle ve doğrula", status: "pending" },
      ],
    }, 300);
    await tool(sid, "c2", "list_dir", "Listele(.)", "src/\nCargo.toml\nREADME.md");
    await tool(sid, "c3", "read_file", "Oku(src/main.rs)", "212 satır okundu");
    if (cancelled.has(sid)) return;
    emit({ sid, type: "tool_start", id: "c4", name: "edit_file", title: "Düzenle(src/main.rs)", args: {} });
    if (demoCfg.perm_mode === "ask") {
      emit({ sid, type: "permission", id: "c4", name: "edit_file", title: "Düzenle(src/main.rs)", key: "edit", detail: "- let n = v.len() - 1;\n+ let n = v.len().saturating_sub(1);" });
      const d = await new Promise<string>((res) => pending.set(`${sid}:c4`, res));
      if (d === "no" || cancelled.has(sid)) {
        emit({ sid, type: "tool_result", id: "c4", output: "Kullanıcı bu işlemi reddetti.", isError: true, kind: "plain", todos: [] });
        emit({ sid, type: "idle", sessions: [] });
        return;
      }
    }
    await sleep(300);
    emit({ sid, type: "tool_result", id: "c4", isError: false, kind: "diff", todos: [], output: "1 satır eklendi, 1 satır silindi\n-   88     let n = v.len() - 1;\n+   88     let n = v.len().saturating_sub(1);" });
    await tool(sid, "c5", "bash", "Bash(cargo test)", "running 12 tests\n............\ntest result: ok. 12 passed; 0 failed\n[çıkış kodu: 0]", {}, 900);
    await stream(sid, "Düzelttim: boş vektörde `len() - 1` taşma yapıyordu, artık `saturating_sub` kullanılıyor.\n\n```rust\nlet n = v.len().saturating_sub(1);\n```\n\nTestler geçti.");
    s.info.updated = Math.floor(Date.now() / 1000);
  } finally {
    emit({ sid, type: "idle", sessions: [...demoSessions.values()].map((x) => x.info) });
  }
}

const demo: Backend = {
  getConfig: async () => ({ ...demoCfg, hasKey: !!(demoCfg.nim_key || demoCfg.sentez_key) }),
  saveConfig: async (cfg) => {
    demoCfg = { ...cfg };
    localStorage.setItem(demoCfgKey, JSON.stringify(demoCfg));
    return { ...demoCfg, hasKey: !!(cfg.nim_key || cfg.sentez_key) };
  },
  setMode: async (mode) => {
    demoCfg.perm_mode = mode as Cfg["perm_mode"];
  },
  listModels: async () => MODELS,
  newSession: async (cwd) => {
    const id = `${Date.now()}-${Math.random().toString(16).slice(2, 6)}`;
    const info: SessionInfo = { id, title: "", cwd, model: demoCfg.model, updated: Math.floor(Date.now() / 1000), running: false, tokensIn: 0, tokensOut: 0 };
    demoSessions.set(id, { info, blocks: [] });
    return info;
  },
  listSessions: async () => [...demoSessions.values()].filter((s) => s.info.title).map((s) => s.info).sort((a, b) => b.updated - a.updated),
  openSession: async (id) => {
    const s = demoSessions.get(id)!;
    return { info: s.info, blocks: s.blocks, running: false };
  },
  deleteSession: async (id) => void demoSessions.delete(id),
  renameSession: async (id, title) => {
    const s = demoSessions.get(id);
    if (s) s.info.title = title;
  },
  setCwd: async (id, cwd) => {
    const s = demoSessions.get(id)!;
    s.info.cwd = cwd;
    return s.info;
  },
  send: async (id, text) => {
    const s = demoSessions.get(id)!;
    if (!s.info.title) s.info.title = text.slice(0, 60);
    void demoRun(id, text);
  },
  stop: async (id) => {
    cancelled.add(id);
    pending.forEach((res, k) => k.startsWith(id) && res("no"));
    emit({ sid: id, type: "notice", text: "Durduruldu." });
    emit({ sid: id, type: "idle", sessions: [] });
    return true;
  },
  reply: async (sid, id, decision) => {
    pending.get(`${sid}:${id}`)?.(decision);
    pending.delete(`${sid}:${id}`);
  },
  listDir: async (path) => {
    if (path.endsWith("src")) return [{ name: "main.rs", path: `${path}/main.rs`, isDir: false }, { name: "lib.rs", path: `${path}/lib.rs`, isDir: false }];
    return [
      { name: "src", path: `${path}/src`, isDir: true },
      { name: "Cargo.toml", path: `${path}/Cargo.toml`, isDir: false },
      { name: "README.md", path: `${path}/README.md`, isDir: false },
    ];
  },
  readText: async (path) => ({ binary: false, truncated: false, size: 120, content: `// ${path}\nfn main() {\n    let v: Vec<i32> = vec![];\n    let n = v.len().saturating_sub(1);\n    println!("{n}");\n}\n` }),
  homeDir: async () => DEMO_CWD,
  gitStatus: async () => ({ branch: "main", files: [{ status: "M", path: "src/main.rs" }, { status: "??", path: "notlar.md" }] }),
  gitDiff: async () => "diff --git a/src/main.rs b/src/main.rs\n@@ -86,7 +86,7 @@ fn main() {\n-    let n = v.len() - 1;\n+    let n = v.len().saturating_sub(1);\n     println!(\"{n}\");",
};

export const api: Backend = isTauri ? real : demo;

export async function onAgentEvent(cb: (e: AgentEvent) => void): Promise<() => void> {
  if (isTauri) return listen<AgentEvent>("agent-event", (e) => cb(e.payload));
  listeners.add(cb);
  return () => void listeners.delete(cb);
}

/** Klasör seçme penceresi (yalnızca masaüstü). */
export async function pickFolder(): Promise<string | null> {
  if (!isTauri) return DEMO_CWD;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ directory: true, multiple: false, title: "Proje klasörünü seç" });
  return typeof r === "string" ? r : null;
}

/** Özel başlık çubuğu düğmeleri. */
export const windowControls = {
  minimize: async () => isTauri && (await import("@tauri-apps/api/window")).getCurrentWindow().minimize(),
  toggleMaximize: async () => isTauri && (await import("@tauri-apps/api/window")).getCurrentWindow().toggleMaximize(),
  close: async () => isTauri && (await import("@tauri-apps/api/window")).getCurrentWindow().close(),
};

/** Bağlantıyı sistem tarayıcısında aç. */
export async function openExternal(url: string) {
  if (!/^https?:\/\//i.test(url)) return;
  if (isTauri) {
    const { openUrl } = await import("@tauri-apps/plugin-opener");
    await openUrl(url);
  } else {
    window.open(url, "_blank", "noopener");
  }
}
