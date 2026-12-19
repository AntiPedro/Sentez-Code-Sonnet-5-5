import { useEffect, useRef } from "react";
import { cn } from "../utils/cn";

type Props = {
  open: boolean;
  onClose: () => void;
  trigger: React.ReactNode;
  children: React.ReactNode;
  align?: "left" | "right";
  className?: string;
  /** Hafif yaylanarak açılan "balon" efekti */
  bouncy?: boolean;
  /** İçindeki öğeler sırayla belirir */
  stagger?: boolean;
};

/** Yukarı doğru açılan, giriş/çıkış geçişli açılır panel. */
export function Popover({ open, onClose, trigger, children, align = "left", className, bouncy, stagger }: Props) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) onClose();
    };
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open, onClose]);

  return (
    <div ref={ref} className="relative">
      {trigger}
      <div
        inert={!open}
        aria-hidden={!open}
        data-open={open}
        className={cn(
          "absolute bottom-full z-30 mb-2 rounded-2xl border border-line bg-panel p-1.5 shadow-[var(--c-shadow)]",
          align === "left" ? "left-0 origin-bottom-left" : "right-0 origin-bottom-right",
          // Açılış: yumuşak. Kapanış: sadece hızlı solma (transform yok, takılma yok).
          open
            ? "visible translate-y-0 scale-100 opacity-100 transition-[opacity,transform] duration-[220ms] ease-[cubic-bezier(0.22,1,0.36,1)]"
            : "pointer-events-none invisible translate-y-0 scale-100 opacity-0 transition-[opacity,visibility] duration-100 ease-out",
          open && bouncy && "duration-[300ms] ease-[cubic-bezier(0.34,1.3,0.64,1)]",
          stagger && "pop-stagger",
          className,
        )}
      >
        {children}
      </div>
    </div>
  );
}
