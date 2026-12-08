//! OBS Browser Source: a local page that draws the overlay with real transparency.
//!
//! `GET /` is the page; `GET /frames` streams frames as `width u32 LE, height u32 LE, RGBA bytes`
//! (straight alpha) until the page closes.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use tiny_skia::Pixmap;

pub const PORT: u16 = 7381;
/// More than OBS ever needs; the rest are refused so stray clients can't pile up threads.
const MAX_VIEWERS: usize = 4;

const PAGE: &str = r#"<!doctype html>
<html><head><meta charset="utf-8"><title>Inlay</title>
<style>html,body{margin:0;height:100%;background:transparent;overflow:hidden}
canvas{width:100%;height:100%;object-fit:contain}</style></head>
<body><canvas id="c"></canvas><script>
const c = document.getElementById('c'), g = c.getContext('2d');
async function run() {
  try {
    const r = await fetch('/frames', {cache: 'no-store'});
    const rd = r.body.getReader();
    let buf = new Uint8Array(0);
    for (;;) {
      const {done, value} = await rd.read();
      if (done) break;
      const b = new Uint8Array(buf.length + value.length); b.set(buf); b.set(value, buf.length); buf = b;
      for (;;) {
        if (buf.length < 8) break;
        const v = new DataView(buf.buffer, buf.byteOffset);
        const w = v.getUint32(0, true), h = v.getUint32(4, true), n = 8 + w * h * 4;
        if (buf.length < n) break;
        if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
        g.putImageData(new ImageData(new Uint8ClampedArray(buf.slice(8, n)), w, h), 0, 0);
        buf = buf.slice(n);
      }
    }
  } catch (e) {}
  g.clearRect(0, 0, c.width, c.height);
  setTimeout(run, 1000);
}
run();
</script></body></html>"#;

#[derive(Default)]
struct Frame {
    seq: u64,
    bytes: Arc<Vec<u8>>,
}

#[derive(Default)]
struct Shared {
    frame: Mutex<Frame>,
    changed: Condvar,
    viewers: AtomicUsize,
}

pub struct BrowserSource {
    shared: Arc<Shared>,
}

impl BrowserSource {
    /// Serves on 127.0.0.1 only, so the overlay never leaves this PC.
    pub fn start() -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, PORT))
            .with_context(|| format!("port {PORT} is taken"))?;
        let shared = Arc::new(Shared::default());
        let accept = shared.clone();
        std::thread::Builder::new()
            .name("obs-source".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    let shared = accept.clone();
                    let _ = std::thread::Builder::new()
                        .name("obs-viewer".into())
                        .spawn(move || serve(stream, &shared));
                }
            })?;
        Ok(Self { shared })
    }

    pub fn url() -> String {
        format!("http://127.0.0.1:{PORT}/")
    }

    /// True while a page is reading frames; only then is a frame worth drawing.
    pub fn watched(&self) -> bool {
        self.shared.viewers.load(Ordering::Relaxed) > 0
    }

    /// `opacity` scales the whole frame, like the screen overlay's.
    pub fn send(&self, pixmap: &Pixmap, opacity: f32) {
        let a = crate::render::alpha_u8(opacity);
        let mut bytes = Vec::with_capacity(8 + pixmap.data().len());
        bytes.extend_from_slice(&pixmap.width().to_le_bytes());
        bytes.extend_from_slice(&pixmap.height().to_le_bytes());
        for p in pixmap.pixels() {
            let c = p.demultiply();
            bytes.extend_from_slice(&[
                c.red(),
                c.green(),
                c.blue(),
                (c.alpha() as u32 * a / 255) as u8,
            ]);
        }
        let mut frame = self.shared.frame.lock().unwrap();
        frame.seq += 1;
        frame.bytes = Arc::new(bytes);
        self.shared.changed.notify_all();
    }
}

fn serve(mut stream: TcpStream, shared: &Shared) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    // A reader that stops reading gets dropped instead of holding its thread.
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let Some((path, host)) = request(&stream) else {
        return;
    };
    // A web page can point a domain at 127.0.0.1; only answer requests addressed to us.
    if !matches!(host.as_str(), h if h == format!("127.0.0.1:{PORT}") || h == format!("localhost:{PORT}"))
    {
        let _ = stream
            .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    }
    match path.as_str() {
        "/" => {
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                PAGE.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(PAGE.as_bytes());
        }
        "/frames" => {
            if shared.viewers.fetch_add(1, Ordering::Relaxed) >= MAX_VIEWERS {
                shared.viewers.fetch_sub(1, Ordering::Relaxed);
                let _ = stream.write_all(
                    b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
                return;
            }
            stream_frames(stream, shared);
            shared.viewers.fetch_sub(1, Ordering::Relaxed);
        }
        _ => {
            let _ = stream.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
        }
    }
}

fn stream_frames(mut stream: TcpStream, shared: &Shared) {
    let head = "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n";
    if stream.write_all(head.as_bytes()).is_err() {
        return;
    }
    let mut seen = 0;
    loop {
        let bytes = {
            let mut frame = shared.frame.lock().unwrap();
            while frame.seq == seen {
                // Wake up now and then to notice a closed page.
                let (f, timeout) = shared
                    .changed
                    .wait_timeout(frame, Duration::from_secs(2))
                    .unwrap();
                frame = f;
                if timeout.timed_out() && frame.seq == seen {
                    break;
                }
            }
            if frame.seq == seen {
                None
            } else {
                seen = frame.seq;
                Some(frame.bytes.clone())
            }
        };
        let sent = match bytes {
            Some(bytes) => stream.write_all(&bytes),
            None => stream.write_all(&[]).and_then(|_| stream.flush()),
        };
        if sent.is_err() || peer_closed(&stream) {
            return;
        }
    }
}

fn peer_closed(stream: &TcpStream) -> bool {
    let _ = stream.set_nonblocking(true);
    let mut probe = [0u8; 1];
    let closed = matches!(stream.peek(&mut probe), Ok(0));
    let _ = stream.set_nonblocking(false);
    closed
}

/// Request path and Host header; `None` for anything that isn't a readable GET.
fn request(stream: &TcpStream) -> Option<(String, String)> {
    let mut reader = BufReader::new(stream.take(8192));
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    if parts.next()? != "GET" {
        return None;
    }
    let path = parts.next()?.split('?').next()?.to_owned();
    let mut host = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).ok()? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.trim().eq_ignore_ascii_case("host")
        {
            host = value.trim().to_ascii_lowercase();
        }
    }
    Some((path, host))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(path: &str, host: &str) -> String {
        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, PORT)).unwrap();
        write!(s, "GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    }

    #[test]
    fn serves_page_and_frames_to_localhost_only() {
        let source = BrowserSource::start().unwrap();
        let host = format!("127.0.0.1:{PORT}");
        assert!(get("/", &host).contains("<canvas"));
        assert!(get("/", &format!("evil.example:{PORT}")).starts_with("HTTP/1.1 403"));
        assert!(get("/nope", &host).starts_with("HTTP/1.1 404"));

        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, PORT)).unwrap();
        write!(s, "GET /frames HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
        while !source.watched() {
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut pixmap = Pixmap::new(2, 1).unwrap();
        pixmap.fill(tiny_skia::Color::from_rgba8(255, 0, 0, 128));
        source.send(&pixmap, 1.0);
        let mut got = Vec::new();
        let mut buf = [0u8; 512];
        let body = loop {
            let n = s.read(&mut buf).unwrap();
            got.extend_from_slice(&buf[..n]);
            if let Some(i) = got.windows(4).position(|w| w == b"\r\n\r\n")
                && got.len() >= i + 4 + 16
            {
                break i + 4;
            }
        };
        let frame = &got[body..body + 16];
        assert_eq!(&frame[..8], &[2, 0, 0, 0, 1, 0, 0, 0]);
        assert_eq!(frame[8], 255, "straight alpha, not premultiplied");
        assert_eq!(frame[11], 128);
    }
}
