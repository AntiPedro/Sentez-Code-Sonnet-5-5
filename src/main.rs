//! Sentez Code — terminalde çalışan yapay zeka kodlama ajanı.

mod agent;
mod api;
mod config;
mod prompt;
mod session;
mod tools;
mod ui;
mod util;

use agent::{AgentEvent, AgentParams, Decision, Shared};
use api::Msg;
use clap::{Parser, Subcommand};
use config::{Config, Effort, PermMode, Provider, MODELS};
use std::io::{IsTerminal, Read, Write};
use tools::ToolCtx;

#[derive(Parser)]
#[command(
    name = "sentez",
    version,
    about = "Sentez Code — terminalde çalışan yapay zeka kodlama ajanı",
    long_about = "Sentez Code: dosya okuyup yazan, kod arayan, komut çalıştıran, web'den bilgi çeken terminal ajanı.\n\nEtkileşimli başlatmak için: sentez\nTek seferlik: sentez -p \"bu projeyi açıkla\""
)]
struct Cli {
    /// İlk mesaj (etkileşimli modda otomatik gönderilir)
    prompt: Vec<String>,

    /// Etkileşimsiz mod: yanıtı yazdırıp çık
    #[arg(short = 'p', long = "print")]
    print: bool,

    /// Bu dizindeki son oturuma devam et
    #[arg(short = 'c', long = "continue")]
    cont: bool,

    /// Model (ör. wave-2, sentez-flow-1 ya da ham model kimliği)
    #[arg(short, long)]
    model: Option<String>,

    /// Düşünme çabası: low | medium | high (düşük | orta | yüksek)
    #[arg(long)]
    effort: Option<String>,

    /// Altyapı: nvidia | sentez
    #[arg(long)]
    provider: Option<String>,

    /// İzin modu: ask | auto-edit | plan | yolo
    #[arg(long = "permission-mode")]
    permission_mode: Option<String>,

    /// Hiçbir şey sormadan tüm araçlara izin ver (= --permission-mode yolo)
    #[arg(short = 'y', long = "yes")]
    yes: bool,

    /// Bu çalıştırma için API anahtarı (kaydedilmez)
    #[arg(long)]
    api_key: Option<String>,

    /// Tek istekte en çok araç turu
    #[arg(long)]
    max_steps: Option<usize>,

    #[command(subcommand)]
    command: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// API anahtarını kaydet
    Login {
        /// Anahtar (verilmezse istenir)
        key: Option<String>,
        /// nvidia | sentez
        #[arg(long)]
        provider: Option<String>,
    },
    /// Kullanılabilir modelleri listele
    Models,
    /// Yapılandırmayı göster
    Config,
}

fn main() {
    let cli = Cli::parse();
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("tokio başlatılamadı");
    let code = rt.block_on(real_main(cli));
    // bekleyen görevleri (ör. öldürülen alt süreçler) beklemeden çık
    rt.shutdown_timeout(std::time::Duration::from_millis(300));
    std::process::exit(code);
}

async fn real_main(cli: Cli) -> i32 {
    let mut cfg = Config::load();

    if let Some(c) = &cli.command {
        return run_subcommand(c, &mut cfg);
    }

    if let Some(p) = cli.provider.as_deref() {
        match Provider::parse(p) {
            Some(p) => cfg.provider = p,
            None => return fail(&format!("Bilinmeyen altyapı: {p} (nvidia | sentez)")),
        }
    }
    if let Some(m) = cli.model.as_deref() {
        let want = m.to_lowercase().replace(' ', "-");
        cfg.model = MODELS
            .iter()
            .find(|x| x.id == want || x.id.trim_start_matches("sentez-") == want)
            .map(|x| x.id.to_string())
            .unwrap_or_else(|| m.to_string());
    }
    if let Some(e) = cli.effort.as_deref() {
        match Effort::parse(e) {
            Some(e) => cfg.effort = e,
            None => return fail("Geçersiz çaba (low | medium | high)"),
        }
    }
    if let Some(m) = cli.permission_mode.as_deref() {
        match PermMode::parse(m) {
            Some(m) => cfg.perm_mode = m,
            None => return fail("Geçersiz izin modu (ask | auto-edit | plan | yolo)"),
        }
    }
    if cli.yes {
        cfg.perm_mode = PermMode::Yolo;
    }
    if let Some(n) = cli.max_steps {
        cfg.max_steps = n;
    }
    if let Some(k) = cli.api_key.as_deref() {
        // yalnızca bu süreç için: ortam değişkeni gibi davran
        let var = if cfg.provider == Provider::Nvidia { "NVIDIA_API_KEY" } else { "SENTEZ_API_KEY" };
        std::env::set_var(var, k);
    }

    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let mut prompt = cli.prompt.join(" ");

    if cli.print {
        if prompt.trim().is_empty() && !std::io::stdin().is_terminal() {
            let mut s = String::new();
            let _ = std::io::stdin().read_to_string(&mut s);
            prompt = s;
        } else if !std::io::stdin().is_terminal() {
            let mut s = String::new();
            let _ = std::io::stdin().read_to_string(&mut s);
            if !s.trim().is_empty() {
                prompt = format!("{prompt}\n\n{s}");
            }
        }
        if prompt.trim().is_empty() {
            return fail("Bir istem ver: sentez -p \"...\"");
        }
        return run_headless(cfg, cwd, prompt).await;
    }

    if !std::io::stdout().is_terminal() || !std::io::stdin().is_terminal() {
        return fail("Etkileşimli mod bir terminal gerektirir. Betik içinde `sentez -p \"istem\"` kullan.");
    }
    let startup = ui::Startup { resume: cli.cont, initial_prompt: if prompt.trim().is_empty() { None } else { Some(prompt) } };
    match ui::run(cfg, cwd, startup).await {
        Ok(_) => 0,
        Err(e) => fail(&format!("Hata: {e}")),
    }
}

fn fail(msg: &str) -> i32 {
    eprintln!("{msg}");
    1
}

fn run_subcommand(c: &Cmd, cfg: &mut Config) -> i32 {
    match c {
        Cmd::Login { key, provider } => {
            if let Some(p) = provider {
                match Provider::parse(p) {
                    Some(p) => cfg.provider = p,
                    None => return fail("Bilinmeyen altyapı (nvidia | sentez)"),
                }
            }
            let key = match key {
                Some(k) => k.clone(),
                None => {
                    print!("{} API anahtarı: ", cfg.provider.label());
                    let _ = std::io::stdout().flush();
                    let mut s = String::new();
                    let _ = std::io::stdin().read_line(&mut s);
                    s.trim().to_string()
                }
            };
            if key.is_empty() {
                return fail("Anahtar boş.");
            }
            cfg.set_key(&key);
            match cfg.save() {
                Ok(_) => {
                    println!("{} anahtarı kaydedildi: {}", cfg.provider.label(), Config::path().display());
                    0
                }
                Err(e) => fail(&format!("Kaydedilemedi: {e}")),
            }
        }
        Cmd::Models => {
            println!("{:<16} {:<48} açıklama", "model", "NVIDIA NIM karşılığı");
            for m in MODELS {
                println!("{:<16} {:<48} {}{}", m.id.trim_start_matches("sentez-"), m.nim, m.desc, if m.thinks { " · düşünür" } else { "" });
            }
            0
        }
        Cmd::Config => {
            let key = cfg.api_key();
            println!("Yapılandırma dosyası: {}", Config::path().display());
            println!("Veri dizini:          {}", config::data_dir().display());
            println!("Altyapı:   {}", cfg.provider.label());
            println!("Model:     {} ({})", cfg.model, cfg.real_model());
            println!("Çaba:      {}", cfg.effort.label());
            println!("İzin modu: {}", cfg.perm_mode.label());
            println!("Anahtar:   {}", if key.is_empty() { "yok".to_string() } else { ui::app::mask_key(&key) });
            0
        }
    }
}

async fn run_headless(cfg: Config, cwd: std::path::PathBuf, prompt: String) -> i32 {
    let shared = Shared::new(cfg.perm_mode);
    let params =
        AgentParams { cfg: cfg.clone(), history: vec![Msg::user(prompt)], ctx: ToolCtx::new(cwd.clone()), shared, use_tools: true };
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let task = tokio::spawn(agent::run(params, tx));
    let mut code = 0;
    let mut wrote_text = false;
    let mut out = std::io::stdout();
    let interrupted = tokio::signal::ctrl_c();
    tokio::pin!(interrupted);
    loop {
        tokio::select! {
            _ = &mut interrupted => { eprintln!("\nDurduruldu."); code = 130; task.abort(); break; }
            ev = rx.recv() => {
                let Some(ev) = ev else { break };
                match ev {
                    AgentEvent::Text(t) => { wrote_text = true; let _ = write!(out, "{t}"); let _ = out.flush(); }
                    AgentEvent::ToolStart { title, .. } => {
                        if wrote_text { let _ = writeln!(out); wrote_text = false; }
                        eprintln!("● {title}");
                    }
                    AgentEvent::ToolResult { output, .. } => {
                        let first: String = output.display.lines().next().unwrap_or("").chars().take(120).collect();
                        if !first.is_empty() { eprintln!("  ⎿ {first}"); }
                    }
                    AgentEvent::Permission { title, reply, .. } => {
                        eprintln!("  ! İzin gerekli ve etkileşim yok: {title} (otomatik izin için --yes kullan)");
                        let _ = reply.send(Decision::No);
                    }
                    AgentEvent::Notice(n) => eprintln!("▸ {n}"),
                    AgentEvent::Error(e) => { eprintln!("\n✗ {e}"); code = 1; break; }
                    AgentEvent::Done => break,
                    _ => {}
                }
            }
        }
    }
    let _ = writeln!(out);
    code
}
