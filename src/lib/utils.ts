export { cn } from "../utils/cn";

export function copyText(text: string) {
  return navigator.clipboard?.writeText(text).catch(() => {});
}

export function baseName(p: string) {
  const parts = p.replace(/[\\/]+$/, "").split(/[\\/]/);
  return parts[parts.length - 1] || p;
}

export function groupLabel(sec: number, now = Date.now()) {
  const days = Math.floor((now - sec * 1000) / 86_400_000);
  if (days <= 0) return "Bugün";
  if (days === 1) return "Dün";
  if (days < 7) return "Son 7 gün";
  if (days < 30) return "Son 30 gün";
  return "Daha eski";
}

export function fmtTokens(n: number) {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1000) return `${(n / 1000).toFixed(1)}k`;
  return String(n);
}

export function loadJSON<T>(key: string, fallback: T): T {
  try {
    const v = localStorage.getItem(key);
    return v ? (JSON.parse(v) as T) : fallback;
  } catch {
    return fallback;
  }
}

export function saveJSON(key: string, v: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(v));
  } catch {
    /* kota dolu olabilir */
  }
}

export function greeting(name: string) {
  const h = new Date().getHours();
  const g = h < 6 ? "İyi geceler" : h < 12 ? "Günaydın" : h < 18 ? "İyi günler" : "İyi akşamlar";
  return name ? `${g}, ${name}` : g;
}
