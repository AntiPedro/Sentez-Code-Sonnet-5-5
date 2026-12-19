import { loadJSON, saveJSON } from "./utils";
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

const DEMO_CWD = "~/sentez-code";
const demoCfgKey = "sentez-code-demo-cfg";
let demoCfg: Cfg = {
  provider: "nvidia",
  nim_key: "",
  sentez_key: "",
  model: "sentez-wave-2",
  effort: "medium",
  perm_mode: "ask",
  max_steps: 60,
  user_name: "",
  hasKey: false,
  version: "0.2.0",
  ...loadJSON<Partial<Cfg>>(demoCfgKey, {}),
};
type Saved = { info: SessionInfo; blocks: Block[] };
const historyKey = "sentez-web-history-v2";
const demoSessions = new Map<string, Saved>(loadJSON<[string, Saved][] | null>(historyKey, null) ?? []);
const persist = () => saveJSON(historyKey, [...demoSessions]);
if (!isTauri && localStorage.getItem(historyKey) === null) {
  const examples = [
    [
      "Model seçici tasarımı",
      "Model ve çaba ayarlarını nasıl değiştiririm?",
      "Görev kutusundaki model adına tıkla. Model satırından Snap, Flow veya Wave seçebilirsin. Çaba kadranını sürükle ya da ok tuşlarını kullan.",
    ],
    ["API entegrasyonu", "API anahtarımı nasıl eklerim?", "Sol alt köşedeki Ayarlar simgesini aç. Sağlayıcını seç, anahtarı gir ve kaydet."],
    ["Koyu tema desteği", "Koyu temayı nasıl açarım?", "Üst çubuktaki ay simgesine tıkla veya `/tema` yaz."],
    [
      "Proje yapısını incele",
      "Projedeki dosyaları nerede görebilirim?",
      "Dosyalar panelini aç ve bir klasörü genişlet. Tarayıcıda kendi klasörünü seçtiğinde dosyalar sadece yerel olarak önizlenir.",
    ],
    [
      "Test senaryoları",
      "Model seçici için hangi testleri yazmalıyım?",
      "Model değiştirme, kayıtlı seçimi geri yükleme, Escape ile kapatma ve klavyeyle çaba ayarlamayı ayrı ayrı test et.",
    ],
  ];
  examples.forEach(([title, q, answer], i) => {
    const id = "sample-" + i;
    demoSessions.set(id, {
      info: {
        id,
        title,
        cwd: i % 2 ? "~/sentez-site" : DEMO_CWD,
        model: demoCfg.model,
        updated: Math.floor(Date.now() / 1000) - 3600 * i,
        running: false,
        tokensIn: 0,
        tokensOut: 0,
      },
      blocks: [
        { k: "user", text: q },
        { k: "text", text: answer },
      ],
    });
  });
  persist();
}
const localFiles = new Map<string, File>();
const runs = new Map<string, AbortController>();
const webKey = () => (demoCfg.provider === "nvidia" ? demoCfg.nim_key : demoCfg.sentez_key);
const current = () => ({ ...demoCfg, hasKey: !!webKey().trim() });
async function runWeb(sid: string, prompt: string) {
  const s = demoSessions.get(sid)!;
  const ctl = new AbortController();
  runs.set(sid, ctl);
  let answer = "";
  const append = (delta: string) => {
    if (ctl.signal.aborted) return;
    answer += delta;
    emit({ sid, type: "text", delta });
  };
  try {
    if (!webKey().trim()) {
      const text = prompt.includes("Testleri")
        ? "Test çalıştırmak için masaüstünde proje klasörünü seç ve test komutunu onayla. Tarayıcı önizlemesi komut çalıştırmaz."
        : prompt.includes("projenin")
          ? "Sentez Code, React arayüzünü Tauri WebView içinde çalıştırır. Rust çekirdeği dosya işlemleri ve araç izinlerinden sorumludur."
          : prompt.includes("hataları")
            ? "Tarayıcıda proje taraması yapamam. İncelememi istediğin kodu sohbete yapıştırıp API bağlantısını etkinleştirebilirsin."
            : "Mesajını kaydettim. Gerçek model yanıtları için Ayarlar bölümünden API anahtarı ekle. Yerel dosya düzenleme ve komut çalıştırma masaüstü sürümünde kullanılabilir.";
      for (const word of ("**Demo modu**\n\n" + text).split(" ")) {
        if (ctl.signal.aborted) break;
        append(word + " ");
        await sleep(42);
      }
    } else {
      const messages = s.blocks
        .flatMap((b) => (b.k === "text" || b.k === "user" ? [{ role: b.k === "user" ? "user" : "assistant", content: b.text }] : []))
        .slice(-21);
      const res = await fetch("/api/chat", {
        method: "POST",
        headers: { "Content-Type": "application/json", Authorization: "Bearer " + webKey().trim() },
        body: JSON.stringify({ messages, provider: demoCfg.provider, model: demoCfg.model, effort: demoCfg.effort }),
        signal: ctl.signal,
      });
      if (!res.ok || !res.body) throw Error(`API isteği başarısız (${res.status}). Sağlayıcıyı, anahtarı ve model erişimini kontrol et.`);
      const reader = res.body.pipeThrough(new TextDecoderStream()).getReader();
      let buffer = "";
      while (true) {
        const { value, done } = await reader.read();
        buffer += value ?? "";
        const lines = buffer.split("\n");
        buffer = done ? "" : lines.pop()!;
        for (const line of lines) {
          if (!line.startsWith("data:")) continue;
          const data = line.slice(5).trim();
          if (!data || data === "[DONE]") continue;
          const chunk = JSON.parse(data);
          const delta = chunk.choices?.[0]?.delta?.content;
          if (typeof delta === "string") append(delta);
        }
        if (done) break;
      }
      if (!answer) throw Error("Model boş yanıt döndürdü. Başka bir model dene.");
    }
  } catch (e) {
    if (!ctl.signal.aborted) {
      const message = e instanceof Error ? e.message : String(e);
      emit({ sid, type: "error", message });
      s.blocks.push({ k: "error", text: message });
    }
  } finally {
    if (answer) s.blocks.push({ k: "text", text: answer });
    s.info.updated = Math.floor(Date.now() / 1000);
    runs.delete(sid);
    persist();
    emit({ sid, type: "idle" });
  }
}
const demo: Backend = {
  getConfig: async () => current(),
  saveConfig: async (cfg) => {
    demoCfg = { ...cfg };
    saveJSON(demoCfgKey, { ...cfg, nim_key: "", sentez_key: "", hasKey: false });
    return current();
  },
  setMode: async (mode) => {
    demoCfg.perm_mode = mode as Cfg["perm_mode"];
  },
  listModels: async () => MODELS,
  newSession: async (cwd) => {
    const id = `${Date.now()}-${Math.random().toString(16).slice(2, 6)}`;
    const info: SessionInfo = {
      id,
      title: "",
      cwd,
      model: demoCfg.model,
      updated: Math.floor(Date.now() / 1000),
      running: false,
      tokensIn: 0,
      tokensOut: 0,
    };
    demoSessions.set(id, { info, blocks: [] });
    return info;
  },
  listSessions: async () =>
    [...demoSessions.values()]
      .filter((s) => s.info.title)
      .map((s) => s.info)
      .sort((a, b) => b.updated - a.updated),
  openSession: async (id) => {
    const s = demoSessions.get(id)!;
    return { info: s.info, blocks: [...s.blocks], running: runs.has(id) };
  },
  deleteSession: async (id) => {
    runs.get(id)?.abort();
    demoSessions.delete(id);
    persist();
  },
  renameSession: async (id, title) => {
    const s = demoSessions.get(id);
    if (s) s.info.title = title;
    persist();
  },
  setCwd: async (id, cwd) => {
    const s = demoSessions.get(id)!;
    s.info.cwd = cwd;
    return s.info;
  },
  send: async (id, text) => {
    const s = demoSessions.get(id)!;
    if (!s.info.title) s.info.title = text.slice(0, 60);
    s.blocks.push({ k: "user", text });
    s.info.model = demoCfg.model;
    persist();
    void runWeb(id, text);
  },
  stop: async (sid) => {
    runs.get(sid)?.abort();
    return true;
  },
  reply: async () => {},
  listDir: async (path) => {
    if (!path.startsWith("~/")) {
      const entries = new Map<string, DirEntry>();
      for (const key of localFiles.keys())
        if (key.startsWith(path + "/")) {
          const [name, ...rest] = key.slice(path.length + 1).split("/");
          entries.set(name, { name, path: path + "/" + name, isDir: rest.length > 0 });
        }
      return [...entries.values()];
    }
    if (path.endsWith("src"))
      return [
        { name: "main.rs", path: `${path}/main.rs`, isDir: false },
        { name: "lib.rs", path: `${path}/lib.rs`, isDir: false },
      ];
    return [
      { name: "src", path: `${path}/src`, isDir: true },
      { name: "Cargo.toml", path: `${path}/Cargo.toml`, isDir: false },
      { name: "README.md", path: `${path}/README.md`, isDir: false },
    ];
  },
  readText: async (path) => {
    const file = localFiles.get(path);
    if (file) {
      const content = await file.slice(0, 120000).text();
      return { binary: content.includes("\0"), truncated: file.size > 120000, size: file.size, content };
    }
    return {
      binary: false,
      truncated: false,
      size: 120,
      content: `// ${path}\nfn main() {\n    let v: Vec<i32> = vec![];\n    let n = v.len().saturating_sub(1);\n    println!("{n}");\n}\n`,
    };
  },
  homeDir: async () => DEMO_CWD,
  gitStatus: async (path) =>
    !path.startsWith("~/")
      ? null
      : {
          branch: "main",
          files: [
            { status: "M", path: "src/main.rs" },
            { status: "??", path: "notlar.md" },
          ],
        },
  gitDiff: async () =>
    'diff --git a/src/main.rs b/src/main.rs\n@@ -86,7 +86,7 @@ fn main() {\n-    let n = v.len() - 1;\n+    let n = v.len().saturating_sub(1);\n     println!("{n}");',
};

export const api: Backend = isTauri ? real : demo;

export async function onAgentEvent(cb: (e: AgentEvent) => void): Promise<() => void> {
  if (isTauri) return listen<AgentEvent>("agent-event", (e) => cb(e.payload));
  listeners.add(cb);
  return () => void listeners.delete(cb);
}

/** Klasör seçme penceresi (yalnızca masaüstü). */
export async function pickFolder(): Promise<string | null> {
  if (!isTauri)
    return new Promise((resolve) => {
      const input = document.createElement("input");
      input.type = "file";
      input.webkitdirectory = true;
      input.oncancel = () => resolve(null);
      input.onchange = () => {
        const files = Array.from(input.files ?? []);
        const root = files[0]?.webkitRelativePath.split("/")[0];
        if (!root) return resolve(null);
        for (const path of localFiles.keys()) if (path.startsWith(root + "/")) localFiles.delete(path);
        for (const file of files) localFiles.set(file.webkitRelativePath, file);
        resolve(root);
      };
      input.click();
    });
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
