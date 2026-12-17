import { useEffect, useRef, useState, type ReactNode } from "react";
import { cn } from "../utils/cn";

/** Sentez işareti: dört köşeli yıldız. */
export function Logo({ size = 24, className, spin }: { size?: number; className?: string; spin?: boolean }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="-12 -12 24 24"
      className={cn(className, spin && "animate-[spin_3s_linear_infinite]")}
      aria-hidden
    >
      <path
        d="M0 -11 C 1.2 -4.6 4.6 -1.2 11 0 C 4.6 1.2 1.2 4.6 0 11 C -1.2 4.6 -4.6 1.2 -11 0 C -4.6 -1.2 -1.2 -4.6 0 -11 Z"
        fill="currentColor"
      />
    </svg>
  );
}

/** Tetikleyici + açılır menü. Dışarı tıklayınca / Esc ile kapanır. */
export function Menu({
  trigger,
  children,
  up = false,
  align = "left",
  className,
  width = "w-72",
}: {
  trigger: (open: boolean, toggle: () => void) => ReactNode;
  children: (close: () => void) => ReactNode;
  up?: boolean;
  align?: "left" | "right";
  className?: string;
  width?: string;
}) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const down = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    const key = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", down);
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("mousedown", down);
      document.removeEventListener("keydown", key);
    };
  }, [open]);

  return (
    <div ref={ref} className="relative">
      {trigger(open, () => setOpen((o) => !o))}
      {open && (
        <div
          className={cn(
            "animate-pop absolute z-50 max-h-[60vh] overflow-y-auto rounded-2xl border border-line bg-panel p-1.5 shadow-[var(--c-shadow)]",
            width,
            up ? "bottom-full mb-2" : "top-full mt-2",
            align === "right" ? "right-0" : "left-0",
            className,
          )}
        >
          {children(() => setOpen(false))}
        </div>
      )}
    </div>
  );
}

export const menuItem =
  "flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[13px] transition-colors hover:bg-hover";

export function IconButton({
  children,
  onClick,
  title,
  active,
  className,
  disabled,
}: {
  children: ReactNode;
  onClick?: () => void;
  title?: string;
  active?: boolean;
  className?: string;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      title={title}
      aria-label={title}
      disabled={disabled}
      onClick={onClick}
      className={cn(
        "grid h-8 w-8 shrink-0 place-items-center rounded-lg text-muted transition-colors hover:bg-hover hover:text-fg disabled:opacity-40",
        active && "bg-hover text-fg",
        className,
      )}
    >
      {children}
    </button>
  );
}

export function Segmented<T extends string>({
  value,
  options,
  onChange,
  className,
}: {
  value: T;
  options: { id: T; label: string }[];
  onChange: (v: T) => void;
  className?: string;
}) {
  return (
    <div className={cn("flex gap-0.5 rounded-xl bg-surface p-0.5", className)}>
      {options.map((o) => (
        <button
          key={o.id}
          type="button"
          onClick={() => onChange(o.id)}
          className={cn(
            "flex-1 rounded-[10px] px-3 py-1.5 text-[12.5px] transition-colors",
            value === o.id ? "bg-bg text-fg shadow-sm" : "text-muted hover:text-fg",
          )}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}
