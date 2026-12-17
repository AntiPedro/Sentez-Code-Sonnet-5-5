# ◆ Sentez Code

Terminalde çalışan, **Rust** ile yazılmış yapay zeka kodlama ajanı. [Sentez](https://github.com/AntiPedro/Sentez-site) web arayüzünün sade siyah-beyaz tasarımını ve model ailesini (Snap · Flow · Wave) terminale taşır.

Tek bir hızlı ikili dosya: dosyaları okur, düzenler, kod arar, komut çalıştırır, web'den bilgi çeker ve bunu izin vererek / sorarak yapar.

```
╭──────────────────────────────────────────────────────────╮
│ ◆ Sentez Code                                     v0.1.0 │
│                                                          │
│   Wave 2 · orta · NVIDIA NIM                             │
│   ~/projem                                               │
╰──────────────────────────────────────────────────────────╯

> main.rs'deki hatayı bul ve düzelt

✻ Düşündü · 4sn
● Önce dosyayı okuyorum.
● Oku(src/main.rs)
  ⎿  212 satır okundu
● Düzenle(src/main.rs)
  ⎿  1 satır eklendi, 1 satır silindi
     - 88     let n = v.len() - 1;
     + 88     let n = v.len().saturating_sub(1);
● Bash(cargo test)
  ⎿  test result: ok. 12 passed; 0 failed
```

## Özellikler

- **Hızlı ve küçük:** tokio + ratatui, LTO'lu tek ikili dosya, anında açılır, akışlı (SSE) yanıt.
- **Sentez arayüzü:** siyah-beyaz ferah tema, composer tarzı giriş kutusu, vizör benzeri model seçici (`/model`), **çaba** ayarı (düşük · orta · yüksek).
- **İki altyapı:** **NVIDIA NIM** (varsayılan, `integrate.api.nvidia.com`) ve **Sentez API** (`sentez-api.vercel.app`). Model eşlemeleri web sitesiyle birebir aynı (Wave 2 = Qwen4 35B, Wave 1 = Nemotron 3.5 Super VL 120B …).
- **Gerçek araç çağırma** (OpenAI `tools`): `read_file`, `write_file`, `edit_file`, `list_dir`, `glob`, `grep`, `bash`, `web_fetch`, `web_search`, `todo_write`.
- **İzin sistemi:** yazma ve komutlar için sorar (diff önizlemeli); `ls`, `git status` gibi salt okunur komutlar sormadan çalışır. "Bu oturumda bir daha sorma" seçeneği. Modlar: `sor` · `otomatik düzenle` · `plan` (salt okunur) · `hepsi` — **Shift+Tab** ile değişir.
- **Güvenli düzenleme:** okumadan yazmaz, `edit_file` eşleşme benzersiz değilse reddeder, renkli diff gösterir.
- **ripgrep hızında arama:** `ignore` + `regex` ile `.gitignore`'a uyan `grep`/`glob`.
- **Proje belleği:** `SENTEZ.md` (ya da `AGENTS.md` / `CLAUDE.md`) her oturumda sistem istemine eklenir; `/init` projeyi inceleyip oluşturur.
- **Oturumlar:** otomatik kaydedilir; `sentez -c` ya da `/resume` ile devam et. `/compact` ile uzun sohbeti özetleyip bağlamı küçült.
- **Muhakeme gösterimi:** düşünme akışı tek satırda özetlenir, `Ctrl+O` ile açılır.
- **Etkileşimsiz mod:** `sentez -p "istem"` — betiklerde ve CI'da; stdin'den veri alır.
- Markdown çizimi (başlık, liste, tablo, kod bloğu, satır içi biçimler), Unicode genişliğe duyarlı satır sarma, yapıştırma desteği, girdi geçmişi, sıra (kuyruk) mesajları.

## Kurulum

Hazır ikili dosyalar için **Releases** sayfasına bak (Linux x86_64/arm64, macOS Intel/Apple Silicon, Windows). Kaynaktan:

```bash
git clone https://github.com/AntiPedro/Sentez-Code-Sonnet-5-5.git
cd Sentez-Code-Sonnet-5-5
./install.sh            # ya da: cargo install --path . --locked
```

Gereksinim: Rust 1.75+ (`install.sh` yoksa rustup ile kurar).

## Başlarken

```bash
sentez login            # NVIDIA NIM anahtarı (https://build.nvidia.com) — ya da:
export NVIDIA_API_KEY=nvapi-...

cd projem
sentez                  # etkileşimli
sentez "bu projeyi açıkla"        # ilk mesajla başlat
sentez -p "testleri çalıştır ve özetle"   # tek seferlik
git diff | sentez -p "bu değişiklikleri incele"
```

Sentez API kullanmak için: `sentez --provider sentez` ve `SENTEZ_API_KEY` (ya da TUI içinde `/provider sentez`, `/key …`).

### Komut satırı

| Seçenek | Anlamı |
| --- | --- |
| `-p, --print` | Yanıtı yazdırıp çık (etkileşimsiz) |
| `-c, --continue` | Bu dizindeki son oturuma devam et |
| `-m, --model <ad>` | `wave-2`, `flow-1`, `snap-2` … ya da ham model kimliği |
| `--effort <low\|medium\|high>` | Düşünme çabası |
| `--provider <nvidia\|sentez>` | Altyapı |
| `--permission-mode <ask\|auto-edit\|plan\|yolo>` | İzin modu |
| `-y, --yes` | Hiçbir şey sorma (= `yolo`) |
| `--max-steps <n>` | Tek istekte en çok araç turu (varsayılan 60) |

Alt komutlar: `sentez login`, `sentez models`, `sentez config`.

### Eğik çizgi komutları

`/help` `/model` `/effort` `/provider` `/key` `/permissions` `/plan` `/clear` `/compact` `/init` `/resume` `/cost` `/status` `/export` `/exit`

### Kısayollar

| Tuş | İş |
| --- | --- |
| `Enter` | Gönder |
| `Alt+Enter` / `Ctrl+J` | Yeni satır (ya da satır sonuna `\`) |
| `Esc` / `Ctrl+C` | Çalışan işi durdur · boşken `Ctrl+C` iki kez: çık |
| `Shift+Tab` | İzin modu: sor → otomatik düzenle → plan → hepsi |
| `PageUp` / `PageDown` | Sohbette kaydır |
| `Ctrl+O` | Düşünme ve araç çıktılarını genişlet |
| `↑` / `↓` | Girdi geçmişi · komut listesi |
| `Ctrl+A/E/U/K/W` | Satır başı/sonu · sil · kelime sil |

## Yapılandırma

| Ne | Nerede |
| --- | --- |
| Ayarlar & anahtarlar | `~/.config/sentez-code/config.json` (Unix'te `0600`) |
| Oturumlar, girdi geçmişi | `~/.local/share/sentez-code/` |
| Ortam değişkenleri | `NVIDIA_API_KEY`, `SENTEZ_API_KEY`, `SENTEZ_PROVIDER`, `SENTEZ_MODEL`, `SENTEZ_BASE_URL`, `SENTEZ_CONFIG_DIR`, `SENTEZ_DATA_DIR` |

Ortam değişkenleri dosyadaki anahtardan önceliklidir. Başka bir OpenAI uyumlu uç nokta için `SENTEZ_BASE_URL` ver.

## Mimari

```
src/
├── main.rs        CLI (clap), başsız mod, alt komutlar
├── config.rs      Ayarlar, model kataloğu (Sentez ↔ NIM eşlemesi), izin modları
├── api.rs         OpenAI uyumlu SSE istemcisi, araç çağrısı birleştirme, yeniden deneme
├── agent.rs       Ajan döngüsü: model → araç → izin → çalıştır → model …
├── prompt.rs      Sistem istemi, SENTEZ.md belleği, git özeti
├── session.rs     Oturum kaydı ve girdi geçmişi
├── tools/         read/write/edit, glob/grep, bash, web
└── ui/            ratatui arayüzü: app (durum), render, markdown, input, theme
```

## Güvenlik

- Yazma ve komut çalıştırma varsayılan olarak onay ister; `plan` modu hiçbir şeyi değiştirmez.
- Araç çıktılarındaki (dosya, web) talimatlar kullanıcıdan gelmiyor sayılır; sistem istemi modele bunu söyler.
- `.env` ve anahtarlar sohbete/commit'e taşınmaz; yapılandırma dosyası yalnızca sahibine açıktır.
- `--yes` / `hepsi` modu yıkıcı komutları da sormadan çalıştırır — yalnızca güvendiğin ortamlarda kullan.

## Geliştirme

```bash
cargo run              # etkileşimli
cargo test             # birim testleri
cargo clippy --all-targets
cargo build --release
```

GitHub Actions: `CI` her push'ta Linux/macOS/Windows'ta test edip derler; `v*` etiketi `Release` iş akışını tetikler ve beş platform için ikili dosyaları Release'e yükler.

Lisans: MIT
