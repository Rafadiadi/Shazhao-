//! Serves the page in a normal browser while working on it:
//!   cargo run --release -p shazhao-core --bin dev -- <data folder> [port]   (http://127.0.0.1:5178)
use shazhao_core::Core;
use std::{io::{BufRead, BufReader, Read, Write}, net::TcpListener, path::PathBuf, sync::Arc};

fn main() {
    let data = PathBuf::from(std::env::args().nth(1).expect("data folder"));
    let core = Arc::new(Core::new(data.clone(), data));
    let ui = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ui").canonicalize().unwrap();
    for stream in TcpListener::bind(format!("127.0.0.1:{}", std::env::args().nth(2).unwrap_or("5178".into()))).unwrap().incoming().flatten() {
        let (core, ui) = (core.clone(), ui.clone());
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut stream = stream;
            // Connections stay open: closing one can cut off its last answer.
            loop {
            let (mut first, mut line, mut length) = (String::new(), String::new(), 0);
            if !reader.read_line(&mut first).is_ok_and(|n| n > 0) { return; }
            while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                if let Some(x) = line.to_ascii_lowercase().strip_prefix("content-length:") { length = x.trim().parse().unwrap_or(0); }
                line.clear();
            }
            let path = first.split(' ').nth(1).unwrap_or("/").split('?').next().unwrap().to_string();
            let (status, kind, body) = if let Some(name) = path.strip_prefix("/api/") {
                let mut body = vec![0; length];
                let _ = reader.read_exact(&mut body);
                match core.call(name, serde_json::from_slice(&body).unwrap_or_default(), &|_| {}) { Ok(v) => ("200 OK", "application/json", v.to_string().into_bytes()), Err(e) => ("400 Bad Request", "text/plain; charset=utf-8", e.into_bytes()) }
            } else {
                let file = ui.join(if path == "/" { "index.html" } else { &path[1..] });
                let kind = match file.extension().and_then(|x| x.to_str()) { Some("html") => "text/html", Some("js") => "text/javascript", Some("css") => "text/css", Some("svg") => "image/svg+xml", _ => "application/octet-stream" };
                match file.canonicalize().ok().filter(|f| f.starts_with(&ui)).and_then(|f| std::fs::read(f).ok()) { Some(bytes) => ("200 OK", kind, bytes), None => ("404 Not Found", "text/plain", b"not found".to_vec()) }
            };
            let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\r\n", body.len());
            let _ = stream.write_all(&body);
            }
        });
    }
}
