//! Terminal arayüzü (ratatui). Siyah-beyaz Sentez teması.

pub mod app;
pub mod input;
pub mod markdown;
pub mod render;
pub mod theme;

use crate::config::Config;
use app::App;
use ratatui::crossterm::event::{self, DisableBracketedPaste, EnableBracketedPaste, Event};
use ratatui::crossterm::execute;
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::mpsc::unbounded_channel;

pub struct Startup {
    pub resume: bool,
    pub initial_prompt: Option<String>,
}

/// Etkileşimli TUI'yi çalıştırır.
pub async fn run(cfg: Config, cwd: PathBuf, startup: Startup) -> anyhow::Result<()> {
    let mut app = App::new(cfg, cwd);

    if startup.resume {
        let sessions = crate::session::list_for_cwd(&app.cwd.to_string_lossy(), 1);
        if let Some(s) = sessions.into_iter().next() {
            app.load_session(s);
        } else {
            app.info("Bu dizinde devam edilecek oturum yok; yeni sohbet başlatıldı.");
        }
    }

    let mut terminal = ratatui::init();
    let _ = execute!(std::io::stdout(), EnableBracketedPaste);

    // terminal olaylarını ayrı iş parçacığında oku
    let (etx, mut erx) = unbounded_channel::<Event>();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop2 = stop.clone();
    let reader = std::thread::spawn(move || {
        while !stop2.load(std::sync::atomic::Ordering::Relaxed) {
            if let Ok(true) = event::poll(Duration::from_millis(100)) {
                match event::read() {
                    Ok(ev) => {
                        if etx.send(ev).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        }
    });

    if let Some(p) = startup.initial_prompt {
        app.submit_text(p);
    }

    let mut ticker = tokio::time::interval(Duration::from_millis(80));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let result: anyhow::Result<()> = async {
        loop {
            if app.dirty {
                terminal.draw(|f| render::draw(f, &mut app))?;
                app.dirty = false;
            }
            if app.should_quit {
                break;
            }
            tokio::select! {
                ev = erx.recv() => match ev {
                    Some(e) => {
                        app.handle_event(e);
                        // art arda gelen olayları (yapıştırma, tuş tekrarı) tek karede işle
                        while let Ok(e) = erx.try_recv() {
                            app.handle_event(e);
                        }
                    }
                    None => break,
                },
                ev = recv_agent(&mut app.agent_rx) => {
                    if let Some(e) = ev {
                        app.handle_agent(e);
                        for _ in 0..64 {
                            let next = app.agent_rx.as_mut().and_then(|rx| rx.try_recv().ok());
                            match next {
                                Some(e) => app.handle_agent(e),
                                None => break,
                            }
                        }
                    } else if app.busy {
                        // kanal beklenmedik şekilde kapandı
                        app.handle_agent(crate::agent::AgentEvent::Error("Ajan beklenmedik şekilde durdu.".into()));
                    }
                }
                _ = ticker.tick() => {
                    app.tick = app.tick.wrapping_add(1);
                    if app.busy || app.ctrl_c_at.is_some() {
                        app.dirty = true;
                    }
                    if let Some(t) = app.ctrl_c_at {
                        if t.elapsed().as_secs() >= 2 {
                            app.ctrl_c_at = None;
                            app.dirty = true;
                        }
                    }
                }
            }
        }
        Ok(())
    }
    .await;

    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = execute!(std::io::stdout(), DisableBracketedPaste);
    ratatui::restore();
    let _ = reader.join();
    app.session.messages = app.history.clone();
    app.session.save();
    result?;
    println!("Görüşürüz! Oturum: sentez --continue ile devam edebilirsin.");
    Ok(())
}

async fn recv_agent(rx: &mut Option<tokio::sync::mpsc::UnboundedReceiver<crate::agent::AgentEvent>>) -> Option<crate::agent::AgentEvent> {
    match rx {
        Some(r) => r.recv().await,
        None => std::future::pending().await,
    }
}
