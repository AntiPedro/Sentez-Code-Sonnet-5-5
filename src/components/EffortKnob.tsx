import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import type { Effort } from "../lib/types";
import { cn } from "../utils/cn";

const LEVELS: { value: Effort; label: string; angle: number }[] = [
  { value: "low", label: "Düşük", angle: -90 },
  { value: "medium", label: "Orta", angle: 0 },
  { value: "high", label: "Yüksek", angle: 90 },
];

const clamp = (v: number, min: number, max: number) => Math.max(min, Math.min(max, v));
const nearest = (angle: number) => clamp(Math.round((angle + 90) / 90), 0, 2);

let audio: AudioContext | undefined;
/** Kadran kademesine oturunca çıkan küçük "tık". */
function tick() {
  try {
    audio ??= new AudioContext();
    const n = 900;
    const buffer = audio.createBuffer(1, n, audio.sampleRate);
    const data = buffer.getChannelData(0);
    for (let i = 0; i < n; i++) data[i] = (Math.random() * 2 - 1) * Math.pow(1 - i / n, 6);
    const source = audio.createBufferSource();
    const filter = audio.createBiquadFilter();
    const gain = audio.createGain();
    source.buffer = buffer;
    filter.type = "bandpass";
    filter.frequency.value = 2400;
    gain.gain.value = 0.3;
    source.connect(filter).connect(gain).connect(audio.destination);
    source.start();
  } catch {
    /* ses desteklenmiyor */
  }
  navigator.vibrate?.(8);
}

export function EffortKnob({ value, onChange }: { value: Effort; onChange: (e: Effort) => void }) {
  const index = Math.max(0, LEVELS.findIndex((l) => l.value === value));
  const [dragAngle, setDragAngle] = useState<number | null>(null);
  const knobRef = useRef<HTMLDivElement>(null);
  const last = useRef(0);
  const wheelLock = useRef(false);

  const angle = dragAngle ?? LEVELS[index].angle;
  const shown = dragAngle === null ? index : nearest(dragAngle);

  const set = (i: number) => {
    const next = clamp(i, 0, 2);
    if (next === index) return;
    tick();
    onChange(LEVELS[next].value);
  };

  // Sayfa kaymasın diye tekerlek olayı passive olmadan dinlenir.
  const setRef = useRef(set);
  setRef.current = set;
  const indexRef = useRef(index);
  indexRef.current = index;
  useEffect(() => {
    const el = knobRef.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      if (wheelLock.current) return;
      wheelLock.current = true;
      window.setTimeout(() => (wheelLock.current = false), 140);
      setRef.current(indexRef.current + (e.deltaY < 0 ? 1 : -1));
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, []);

  const pointerAngle = (e: PointerEvent) => {
    const r = knobRef.current!.getBoundingClientRect();
    return (Math.atan2(e.clientX - r.left - r.width / 2, r.top + r.height / 2 - e.clientY) * 180) / Math.PI;
  };

  const release = () => {
    if (dragAngle === null) return;
    const next = nearest(dragAngle);
    setDragAngle(null);
    if (next !== index) onChange(LEVELS[next].value);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const keys: Record<string, number> = {
      ArrowRight: index + 1,
      ArrowUp: index + 1,
      ArrowLeft: index - 1,
      ArrowDown: index - 1,
      Home: 0,
      End: 2,
    };
    if (e.key in keys) {
      e.preventDefault();
      set(keys[e.key]);
    }
  };

  return (
    <div className="px-2 pb-2 pt-1.5">
      <div className="flex items-center justify-between px-1">
        <span className="text-sm font-semibold">{LEVELS[shown].label}</span>
        <span
          className={cn(
            "rounded-full bg-surface px-2 py-0.5 text-[11px] font-medium text-muted transition-opacity",
            shown !== 1 && "opacity-0",
          )}
        >
          Önerilen
        </span>
      </div>

      <div className="dial">
        <div className="dial-well" />
        <i className="dial-index" />
        <div
          ref={knobRef}
          role="slider"
          tabIndex={0}
          aria-label="Çaba seviyesi"
          aria-valuemin={0}
          aria-valuemax={2}
          aria-valuenow={shown}
          aria-valuetext={LEVELS[shown].label}
          className={cn("dial-knob", dragAngle !== null && "is-dragging")}
          onPointerDown={(e) => {
            e.preventDefault();
            e.currentTarget.setPointerCapture(e.pointerId);
            e.currentTarget.focus({ preventScroll: true });
            last.current = pointerAngle(e);
            setDragAngle(angle);
          }}
          onPointerMove={(e) => {
            if (dragAngle === null) return;
            const now = pointerAngle(e);
            const delta = ((now - last.current + 540) % 360) - 180;
            last.current = now;
            const next = clamp(dragAngle + delta, -90, 90);
            if (nearest(next) !== nearest(dragAngle)) tick();
            setDragAngle(next);
          }}
          onPointerUp={release}
          onPointerCancel={release}
          onKeyDown={onKeyDown}
        >
          <div className="dial-rotor" style={{ transform: `rotate(${angle}deg)` }}>
            <b className="dial-grip" />
            {LEVELS.map((l, i) => (
              <span key={l.value} className={cn("dial-mark", i === shown && "is-on")} style={{ transform: `rotate(${-l.angle}deg)` }}>
                <svg viewBox="0 0 12 14" aria-hidden="true">
                  {[0, 1, 2].map((bar) => (
                    <rect key={bar} x={bar * 4.3} y={8 - bar * 3.5} width="3" height={6 + bar * 3.5} rx=".8" opacity={bar <= i ? 1 : 0.28} />
                  ))}
                </svg>
              </span>
            ))}
          </div>
          <div className="dial-sheen" />
        </div>
      </div>
    </div>
  );
}
