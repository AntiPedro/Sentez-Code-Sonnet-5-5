//! Uçtan uca: sahte bir OpenAI uyumlu sunucu ile Engine → ajan döngüsü → araç → olaylar.

use sentez_core::engine::Engine;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn read_request(sock: &mut tokio::net::TcpStream) {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    loop {
        let n = sock.read(&mut tmp).await.unwrap_or(0);
        if n == 0 {
            return;
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buf[..pos]).to_lowercase();
            let len =
                head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(0);
            if buf.len() >= pos + 4 + len {
                return;
            }
        }
    }
}

#[tokio::test]
async fn full_agent_turn() {
    let tmp = std::env::temp_dir().join(format!("sentez-it-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::write(tmp.join("merhaba.txt"), "selam").unwrap();
    std::env::set_var("SENTEZ_CONFIG_DIR", tmp.join("cfg"));
    std::env::set_var("SENTEZ_DATA_DIR", tmp.join("data"));
    std::env::set_var("SENTEZ_PROVIDER", "sentez");
    std::env::set_var("SENTEZ_API_KEY", "test-key");

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    std::env::set_var("SENTEZ_BASE_URL", format!("http://{}", listener.local_addr().unwrap()));
    tokio::spawn(async move {
        let mut n = 0;
        loop {
            let (mut sock, _) = listener.accept().await.unwrap();
            read_request(&mut sock).await;
            n += 1;
            let body = if n == 1 {
                let args = serde_json::to_string(&serde_json::json!({ "path": "." })).unwrap();
                let chunk = serde_json::json!({"choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"id":"call1","type":"function","function":{"name":"list_dir","arguments":args}}]},"finish_reason":null}]});
                format!("data: {chunk}\n\ndata: [DONE]\n\n")
            } else {
                let c1 = serde_json::json!({"choices":[{"index":0,"delta":{"content":"Klasörde "},"finish_reason":null}]});
                let c2 = serde_json::json!({"choices":[{"index":0,"delta":{"content":"bir dosya var."},"finish_reason":"stop"}]});
                format!("data: {c1}\n\ndata: {c2}\n\ndata: [DONE]\n\n")
            };
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            let _ = sock.write_all(resp.as_bytes()).await;
            let _ = sock.shutdown().await;
        }
    });

    let events: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(vec![]));
    let sink = events.clone();
    let engine = Engine::new(Arc::new(move |v| sink.lock().unwrap().push(v)));

    let info = engine.new_session(&tmp.display().to_string()).unwrap();
    let sid = info["id"].as_str().unwrap().to_string();
    engine.send(&sid, "klasörde ne var?".into()).unwrap();

    let mut ok = false;
    for _ in 0..200 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        if events.lock().unwrap().iter().any(|e| e["type"] == "idle") {
            ok = true;
            break;
        }
    }
    let evs = events.lock().unwrap().clone();
    assert!(ok, "ajan bitmedi: {evs:?}");
    assert!(!evs.iter().any(|e| e["type"] == "error"), "hata olayı: {evs:?}");
    let types: Vec<&str> = evs.iter().filter_map(|e| e["type"].as_str()).collect();
    assert!(types.contains(&"tool_start") && types.contains(&"tool_result"), "{types:?}");
    let text: String = evs.iter().filter(|e| e["type"] == "text").filter_map(|e| e["delta"].as_str()).collect();
    assert_eq!(text, "Klasörde bir dosya var.");
    let res = evs.iter().find(|e| e["type"] == "tool_result").unwrap();
    assert!(res["output"].as_str().unwrap().contains("girdi"), "{res}");

    // oturum kaydedildi ve geri yüklenebiliyor
    let list = engine.sessions();
    assert_eq!(list.len(), 1);
    let opened = engine.open_session(&sid).unwrap();
    let blocks = opened["blocks"].as_array().unwrap();
    assert!(blocks.iter().any(|b| b["k"] == "tool"));
    assert!(blocks.iter().any(|b| b["k"] == "text" && b["text"] == "Klasörde bir dosya var."));
}
