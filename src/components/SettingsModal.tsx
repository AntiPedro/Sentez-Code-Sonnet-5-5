import { EffortKnob } from "./EffortKnob";
import { useEffect, useState, type ReactNode } from "react";
import { Check, Eye, EyeOff, X } from "lucide-react";
import type { Cfg, Effort, ModelInfo, PermMode, Provider } from "../lib/types";
import { isTauri, openExternal } from "../lib/bridge";
import { cn } from "../utils/cn";
import { Segmented } from "./ui";
import { EFFORT_LABEL, MODE_LABEL } from "./Composer";

export type Theme = "dark" | "light" | "system";

function Field({ label, hint, children }: { label: string; hint?: ReactNode; children: ReactNode }) {
  return (
    <div className="border-b border-line py-5 last:border-0">
      <div className="mb-2.5 text-[13.5px] font-medium">{label}</div>
      {children}
      {hint && <div className="mt-2 text-[12px] leading-relaxed text-muted">{hint}</div>}
    </div>
  );
}

export function SettingsModal({
  cfg,
  models,
  theme,
  onTheme,
  onSave,
  onClose,
}: {
  cfg: Cfg;
  models: ModelInfo[];
  theme: Theme;
  onTheme: (t: Theme) => void;
  onSave: (c: Cfg) => void;
  onClose: () => void;
}) {
  const [d, setD] = useState<Cfg>(cfg);
  const [show, setShow] = useState(false);
  const set = <K extends keyof Cfg>(k: K, v: Cfg[K]) => setD((x) => ({ ...x, [k]: v }));
  const keyField = d.provider === "nvidia" ? "nim_key" : "sentez_key";

  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onClose]);

  const input = "h-10 w-full rounded-xl bg-surface px-3.5 text-[14px] outline-none ring-1 ring-line transition focus:ring-fg/40";
  const dirty = JSON.stringify(d) !== JSON.stringify(cfg);

  return (
    <div
      className="animate-fade-in fixed inset-0 z-[80] grid place-items-center bg-black/50 p-6 backdrop-blur-[2px]"
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <div className="animate-pop flex max-h-full w-full max-w-xl flex-col overflow-hidden rounded-3xl border border-line bg-panel shadow-[var(--c-shadow)]">
        <div className="flex items-center justify-between px-6 pb-2 pt-5">
          <h2 className="text-[17px] font-semibold tracking-tight">Ayarlar</h2>
          <button onClick={onClose} aria-label="Kapat" className="grid h-8 w-8 place-items-center rounded-lg text-muted hover:bg-hover hover:text-fg">
            <X size={18} />
          </button>
        </div>

        <div className="min-h-0 flex-1 overflow-y-auto px-6">
          <Field
            label="Altyapı"
            hint={
              d.provider === "nvidia"
                ? "NVIDIA NIM: Sentez modelleri gerçek NIM modellerine eşlenir. Ücretsiz anahtar: build.nvidia.com"
                : "Sentez API: OpenAI uyumlu uç nokta (sentez-api.vercel.app)."
            }
          >
            <Segmented<Provider>
              value={d.provider}
              onChange={(v) => set("provider", v)}
              options={[
                { id: "nvidia", label: "NVIDIA NIM" },
                { id: "sentez", label: "Sentez API" },
              ]}
            />
          </Field>

          <Field
            label={`${d.provider === "nvidia" ? "NVIDIA NIM" : "Sentez"} API anahtarı`}
            hint={
              <>
                {isTauri
                  ? "Anahtar yalnızca bu bilgisayardaki ayar dosyanda saklanır."
                  : "Anahtar sayfa yenilenene kadar bellekte kalır ve sohbet isteğiyle bu uygulamanın sunucusu üzerinden sağlayıcıya iletilir. Tarayıcıda dosyalar modele gönderilmez."}{" "}
                {d.provider === "nvidia" && (
                  <button className="underline underline-offset-2 hover:text-fg" onClick={() => openExternal("https://build.nvidia.com")}>
                    Anahtar al
                  </button>
                )}
              </>
            }
          >
            <div className="relative">
              <input
                type={show ? "text" : "password"}
                value={d[keyField]}
                onChange={(e) => set(keyField, e.target.value)}
                placeholder={d.provider === "nvidia" ? "nvapi-…" : "sk-…"}
                spellCheck={false}
                autoComplete="off"
                className={cn(input, "selectable pr-10 font-mono text-[13px]")}
              />
              <button
                onClick={() => setShow((s) => !s)}
                aria-label="Göster / gizle"
                className="absolute right-2.5 top-1/2 -translate-y-1/2 text-muted hover:text-fg"
              >
                {show ? <EyeOff size={16} /> : <Eye size={16} />}
              </button>
            </div>
          </Field>

          <Field label="Model">
            <div className="grid grid-cols-2 gap-1.5">
              {models.map((m) => (
                <button
                  key={m.id}
                  onClick={() => set("model", m.id)}
                  className={cn(
                    "flex items-center gap-2 rounded-xl border px-3 py-2 text-left transition-colors",
                    d.model === m.id ? "border-fg/50 bg-hover" : "border-line hover:bg-hover",
                  )}
                >
                  <span className="min-w-0 flex-1">
                    <span className="block text-[13.5px]">{m.name}</span>
                    <span className="block truncate text-[11.5px] text-muted">{m.desc}</span>
                  </span>
                  {d.model === m.id && <Check size={14} />}
                </button>
              ))}
            </div>
          </Field>

          <Field
            label="Çaba (muhakeme modelleri)"
            hint={
              d.provider === "nvidia"
                ? "NVIDIA NIM modelin varsayılan çabasını kullanır. Seçimin Sentez API için kaydedilir."
                : "Flow 3 ve Wave modellerinde geçerlidir."
            }
          >
            <div className="mx-auto max-w-56">
              <EffortKnob value={d.effort} onChange={(v) => set("effort", v)} />
            </div>
            <Segmented<Effort>
              value={d.effort}
              onChange={(v) => set("effort", v)}
              options={(["low", "medium", "high"] as Effort[]).map((e) => ({ id: e, label: EFFORT_LABEL[e] }))}
            />
          </Field>

          <Field label="İzin modu" hint="Ajanın dosya yazma ve komut çalıştırma işlemlerinde sana ne zaman soracağını belirler.">
            <Segmented<PermMode>
              value={d.perm_mode}
              onChange={(v) => set("perm_mode", v)}
              options={(["ask", "auto-edit", "plan", "yolo"] as PermMode[]).map((m) => ({ id: m, label: MODE_LABEL[m] }))}
            />
          </Field>

          <Field label="Adın" hint="Kenar çubuğunda görünen adın.">
            <input value={d.user_name} onChange={(e) => set("user_name", e.target.value)} placeholder="Adın" className={input} />
          </Field>

          <Field label="En çok araç turu" hint="Tek bir istekte ajanın atabileceği en fazla adım sayısı.">
            <input
              type="number"
              min={1}
              max={500}
              value={d.max_steps}
              onChange={(e) => set("max_steps", Math.max(1, Math.min(500, Number(e.target.value) || 60)))}
              className={cn(input, "w-28")}
            />
          </Field>

          <Field label="Tema">
            <Segmented<Theme>
              value={theme}
              onChange={onTheme}
              options={[
                { id: "dark", label: "Koyu" },
                { id: "light", label: "Açık" },
                { id: "system", label: "Sistem" },
              ]}
            />
          </Field>

          <div className="py-4 text-center text-[11.5px] text-muted">Sentez Code {cfg.version ? `v${cfg.version}` : ""} · Rust ile yazıldı</div>
        </div>

        <div className="flex justify-end gap-2 border-t border-line px-6 py-3.5">
          <button onClick={onClose} className="rounded-xl px-4 py-2 text-[13.5px] text-muted hover:bg-hover hover:text-fg">
            Vazgeç
          </button>
          <button
            onClick={() => (onSave(d), onClose())}
            disabled={!dirty}
            className="rounded-xl bg-ink px-5 py-2 text-[13.5px] font-medium text-ink-fg transition-opacity hover:opacity-85 disabled:opacity-40"
          >
            Kaydet
          </button>
        </div>
      </div>
    </div>
  );
}
