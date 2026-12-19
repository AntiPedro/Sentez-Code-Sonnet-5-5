# ✦ Sentez Code

**Rust ile yazılmış, masaüstünde çalışan yapay zeka kodlama ajanı.** [Sentez](https://github.com/AntiPedro/Sentez-site) web arayüzünün sade siyah-beyaz tasarımını (Snap · Flow · Wave model ailesi dahil) gerçek bir masaüstü uygulamasına taşır: bir proje klasörü seç, görevi yaz; Sentez dosyaları okur, düzenler, kod arar, komut çalıştırır ve sonucu doğrular.

> Tek tıkla kurulum: [**Releases**](../../releases) sayfasından Windows (`.exe` / `.msi`), macOS (`.dmg`) ya da Linux (`.deb` / `.AppImage`) dosyasını indir.

## Özellikler

| | |
| --- | --- |
| **Gerçek ajan döngüsü** | Model → araç çağrısı → izin → çalıştırma → model … Akışlı (SSE) yanıt, muhakeme ("Düşündü") blokları, görev listesi. |
| **Araçlar** | `read_file`, `write_file`, `edit_file`, `list_dir`, `glob`, `grep`, `bash` (PowerShell / bash), `web_fetch`, `web_search`, `todo_write`. |
| **İzin modları** | **Sor** · **Otomatik düzenle** · **Plan** (salt okunur) · **Serbest**. İşlem öncesi diff önizlemesi; `1` evet, `2` bu oturumda hep, `3` hayır. |
| **Proje odaklı** | Her sohbet bir klasöre bağlı. Sol menüde projeler, sohbet geçmişi, arama (`Ctrl+K`). `SENTEZ.md` / `AGENTS.md` / `CLAUDE.md` proje belleği olarak okunur. |
| **Dosya paneli** | Sağda dosya ağacı, kod önizleme ve **git değişiklikleri** (renkli diff). |
| **Sentez modelleri** | Wave 1–2, Flow 1–3, Snap 1–2 → NVIDIA NIM modellerine eşlenir. Çaba: düşük / orta / yüksek. |
| **Hızlı ve küçük** | Çekirdek saf Rust (`tokio` + `reqwest`/rustls), arayüz Tauri (sistem WebView'ı) — Electron yok. |
| **Gizlilik** | API anahtarı yalnızca yerel ayar dosyanda durur; istekler doğrudan sağlayıcıya gider, aracı sunucu yoktur. |

## WebView arayüzü

Model düğmesindeki Model ve Çaba menüleri, kadran, açılır panel ve ilgili stiller [Sentez-site](https://github.com/AntiPedro/Sentez-site/tree/a7f5abcd7b99a8463789fb5b561da10196f6d1bb) arayüzünden uyarlanmıştır. Kadranı sürükle veya ok tuşlarını kullan. Sentez API, muhakeme modellerinde çaba ayarını alır; NVIDIA NIM kendi varsayılanını kullanır. Tauri yerel HTML paketini çalıştırır; uzak bir sayfaya Rust komut yetkisi verilmez.

Tarayıcıda örnek sohbetler ve geçmiş yereldir. Yerel klasörler yalnızca önizlenir. Tarayıcıdan canlı sohbet için aynı kökende `/api/chat` sunucusu gerekir; tek başına Vite önizlemesinde anahtarsız demo kullan. Masaüstü uygulaması bu sunucuya ihtiyaç duymaz.

## Kullanım

1. Uygulamayı aç → ⚙ **Ayarlar** → [build.nvidia.com](https://build.nvidia.com) anahtarını yapıştır (ya da `NVIDIA_API_KEY` ortam değişkeni).
2. Composer'ın altından **proje klasörünü** seç.
3. Görevi yaz. `/` ile komutlar: `/yeni` `/ayarlar` `/dosyalar` `/izin` `/tema` `/durdur`.

Kısayollar: `Ctrl+N` yeni sohbet · `Ctrl+K` ara · `Ctrl+B` kenar çubuğu · `Ctrl+,` ayarlar · `Esc` ajanı durdur.

Ortam değişkenleri: `NVIDIA_API_KEY`, `SENTEZ_API_KEY`, `SENTEZ_PROVIDER` (`nvidia`|`sentez`), `SENTEZ_MODEL`, `SENTEZ_BASE_URL`, `SENTEZ_CONFIG_DIR`, `SENTEZ_DATA_DIR`.

## Mimari

```
crates/sentez-core   saf Rust çekirdek (arayüzden bağımsız, test edilir)
  api.rs             OpenAI uyumlu akışlı sohbet istemcisi (NIM / Sentez API)
  agent.rs           ajan döngüsü, izin akışı, bağlam kırpma
  tools/             dosya, arama, kabuk, web araçları
  engine.rs          oturum motoru: Tauri'ye JSON olayları yayar
  session.rs         sohbetlerin diske kaydı
src-tauri            ince Tauri katmanı (komutlar + olay köprüsü)
src                  React + Tailwind arayüzü (Sentez tasarımı)
```

Arayüz tarayıcıda da açılır; bu durumda gerçek model çağırmayan bir **demo arka ucu** kullanır.

## Geliştirme

```bash
npm install
npx tauri dev          # masaüstü uygulaması (Rust + WebView)
npm run dev            # yalnızca arayüz, demo arka uçla

cargo test -p sentez-core    # çekirdek testleri (sahte sunucuyla uçtan uca ajan testi dahil)
npx tauri build              # kurulum dosyalarını üret (src-tauri/target/release/bundle)
```

Gereksinimler: Rust (stable), Node 20+. Linux'ta ayrıca `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`.

### GitHub'da derleme

`.github/workflows/release.yml`, `main`'e her push'ta Windows / macOS / Linux için kurulum dosyalarını derler ve **Releases**'e yükler. `ci.yml` çekirdek testlerini (fmt, clippy, test) ve arayüz derlemesini çalıştırır.

## Lisans

MIT
