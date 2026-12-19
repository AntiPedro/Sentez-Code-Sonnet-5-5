import { useEffect, useMemo, useRef, useState } from "react";
import { Check, ChevronDown, ChevronRight } from "lucide-react";
import type { ModelInfo as ApiModel, Effort } from "../lib/types";
import { isImageModel, prettyName } from "../lib/models";
import { Popover } from "./Popover";
import { EffortKnob } from "./EffortKnob";
import { cn } from "../utils/cn";

export const EFFORTS: { value: Effort; label: string; badge?: string }[] = [
  { value: "low", label: "Düşük" },
  { value: "medium", label: "Orta", badge: "Önerilen" },
  { value: "high", label: "Yüksek" },
];

type Props = {
  models: ApiModel[];
  selected: string;
  onSelect: (id: string) => void;
  effort: Effort;
  onEffort: (e: Effort) => void;
};

type Sub = "effort" | "model" | null;

export function ModelPicker({ models, selected, onSelect, effort, onEffort }: Props) {
  const [open, setOpen] = useState(false);
  const [sub, setSub] = useState<Sub>(null);
  const [flyRight, setFlyRight] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const closeTimer = useRef<number | undefined>(undefined);

  const selectedImage = isImageModel(models.find((m) => m.id === selected));
  const effortLabel = EFFORTS.find((e) => e.value === effort)?.label;

  // Tüm modeller tek listede, sırayla; görsel modeller en sonda.
  const sorted = useMemo(() => [...models].sort((a, b) => Number(isImageModel(a)) - Number(isImageModel(b))), [models]);

  const close = () => {
    setOpen(false);
    setSub(null);
  };

  useEffect(() => () => window.clearTimeout(closeTimer.current), []);

  const hoverSub = (s: Sub) => {
    window.clearTimeout(closeTimer.current);
    // Sağda yer varsa yan menü sağa, yoksa sola açılır.
    const rect = rootRef.current?.getBoundingClientRect();
    if (rect) setFlyRight(rect.right + 268 < window.innerWidth);
    setSub(s);
  };
  const leaveSub = () => {
    window.clearTimeout(closeTimer.current);
    closeTimer.current = window.setTimeout(() => setSub(null), 160);
  };

  const modelRow = (m: ApiModel, index: number) => {
    const active = selected === m.id;
    return (
      <button
        key={`${m.id}-${open}`}
        style={{ animationDelay: `${40 + index * 30}ms` }}
        onClick={() => {
          onSelect(m.id);
          close();
        }}
        className={cn(
          "flex w-full items-center justify-between gap-4 rounded-xl px-3 py-2 text-left text-sm transition-colors duration-150 hover:bg-hover",
          open && "animate-row-in",
          active && "bg-surface",
        )}
      >
        <span className="truncate">{prettyName(m.id)}</span>
        <Check size={15} className={cn("shrink-0 transition-all duration-200", active ? "scale-100 opacity-100" : "scale-50 opacity-0")} />
      </button>
    );
  };

  const effortKnob = <EffortKnob value={effort} onChange={onEffort} />;

  // Masaüstü: ana menünün soluna açılan alt menü
  const flyout = (visible: boolean, children: React.ReactNode, width: string) => (
    <div
      inert={!visible}
      onMouseEnter={() => visible && window.clearTimeout(closeTimer.current)}
      className={cn(
        "absolute bottom-0 z-40 hidden rounded-2xl border border-line bg-panel p-1.5 shadow-[var(--c-shadow)] lg:block",
        flyRight ? "left-full ml-3 origin-bottom-left" : "right-full mr-3 origin-bottom-right",
        "transition-[opacity,transform] duration-200 ease-out-soft",
        visible ? "translate-x-0 scale-100 opacity-100" : cn("pointer-events-none scale-95 opacity-0", flyRight ? "-translate-x-2" : "translate-x-2"),
        width,
      )}
    >
      <div className="max-h-[70vh] overflow-y-auto">{children}</div>
    </div>
  );

  // Mobil: satırın altında açılan iç içe liste
  const inline = (key: Exclude<Sub, null>, children: React.ReactNode) => (
    <div
      className={cn(
        "grid transition-[grid-template-rows,opacity] duration-300 ease-smooth lg:hidden",
        sub === key ? "grid-rows-[1fr] opacity-100" : "grid-rows-[0fr] opacity-0",
      )}
    >
      <div className="overflow-hidden" inert={sub !== key}>
        <div className="ml-2 border-l border-line pl-1 pt-0.5">{children}</div>
      </div>
    </div>
  );

  const subRow = (key: Exclude<Sub, null>, label: string, value?: string, disabled?: boolean) => {
    const isOpen = sub === key;
    return (
      <button
        onClick={() => hoverSub(key)}
        onMouseEnter={() => hoverSub(key)}
        disabled={disabled}
        aria-haspopup="menu"
        aria-expanded={isOpen}
        className={cn(
          "flex w-full items-center justify-between gap-4 rounded-xl px-3 py-2 text-left text-sm transition-colors duration-150 hover:bg-hover disabled:pointer-events-none disabled:opacity-40",
          isOpen && "bg-hover",
        )}
      >
        <span>{label}</span>
        <span className="flex items-center gap-1 text-muted">
          {value}
          <ChevronRight size={15} className={cn("transition-transform duration-300 ease-smooth", isOpen && "rotate-90 lg:rotate-0")} />
        </span>
      </button>
    );
  };

  return (
    <Popover
      open={open}
      onClose={close}
      align="right"
      className="picker-popup w-64 rounded-2xl"
      bouncy
      trigger={
        <button
          onClick={() => {
            setOpen((o) => !o);
            setSub(null);
          }}
          aria-haspopup="menu"
          aria-expanded={open}
          className={cn(
            "inline-flex h-9 max-w-[190px] items-center gap-1.5 rounded-full border border-line bg-bg px-3.5 active:scale-95 text-[13px] font-medium transition duration-150 hover:bg-hover sm:max-w-none",
            open && "bg-hover",
          )}
        >
          <span className="truncate">{prettyName(selected)}</span>
          {!selectedImage && <span className="text-muted">{effortLabel}</span>}
          <ChevronDown size={14} className={cn("shrink-0 text-muted transition-transform duration-300 ease-smooth", open && "rotate-180")} />
        </button>
      }
    >
      <div ref={rootRef} onMouseLeave={leaveSub}>
        <div className="relative">
          {subRow("model", "Model", prettyName(selected))}
          {flyout(sub === "model", sorted.map(modelRow), "w-56")}
          {inline("model", sorted.map(modelRow))}
        </div>

        <div className="mx-2 my-1 h-px bg-line" />

        <div className="relative">
          {subRow("effort", "Çaba", effortLabel, selectedImage)}
          {!selectedImage && flyout(sub === "effort", effortKnob, "w-56")}
          {!selectedImage && inline("effort", effortKnob)}
        </div>
      </div>
    </Popover>
  );
}
