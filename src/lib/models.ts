export function isImageModel(m?: { id: string; type?: string } | null) {
  return !!m && (m.type === "image" || m.id.startsWith("foto"));
}

/** "sentez-wave-1" -> "Wave 1", "fotosentez-1" -> "Foto 1" (marka öneki olmadan). */
export function prettyName(id: string) {
  return id
    .replace(/^sentez-/, "")
    .replace(/^fotosentez/, "foto")
    .split("-")
    .filter(Boolean)
    .map((p) => p.charAt(0).toUpperCase() + p.slice(1))
    .join(" ");
}
