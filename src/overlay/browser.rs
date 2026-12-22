//! OBS Browser Source: a local page that draws the overlay with real transparency.
//!
//! `GET /` is the page; `GET /frames` streams frames as `width, height, monitor width, monitor
//! height, x, y` (u32 LE) and `RGBA bytes` (straight alpha) until the page closes. The page shows
//! the overlay alone, or with `?full` where it sits on a monitor-sized canvas, so it follows the
//! profile's corner and size.
//!
//! `GET /cursor` is a second page, the size of the monitor, for the cursor effects alone;
//! `GET /cursor-frames` streams one JSON line per change: where the effects are. The page draws them
//! as `cursor_style` does, since sending pictures of them was too slow.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use tiny_skia::Pixmap;

pub const PORT: u16 = 7381;
/// More than OBS ever needs (a page per screen and scene); the rest are refused so stray clients
/// can't pile up threads.
const MAX_VIEWERS: usize = 16;

const PAGE: &str = r#"<!doctype html>
<html><head><meta charset="utf-8"><title>Inlay</title>
<style>html,body{margin:0;height:100%;background:transparent;overflow:hidden}
canvas{width:100%;height:100%;object-fit:contain}</style></head>
<body><canvas id="c"></canvas><script>
const c = document.getElementById('c'), g = c.getContext('2d');
const full = new URLSearchParams(location.search).has('full');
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
        if (buf.length < 24) break;
        const v = new DataView(buf.buffer, buf.byteOffset);
        const u = i => v.getUint32(i * 4, true);
        const w = u(0), h = u(1), n = 24 + w * h * 4;
        if (buf.length < n) break;
        const cw = full ? u(2) : w, ch = full ? u(3) : h;
        if (c.width !== cw || c.height !== ch) { c.width = cw; c.height = ch; }
        g.clearRect(0, 0, cw, ch);
        const x = full ? v.getInt32(16, true) : 0, y = full ? v.getInt32(20, true) : 0;
        g.putImageData(new ImageData(new Uint8ClampedArray(buf.slice(24, n)), w, h), x, y);
        buf = buf.slice(n);
      }
    }
  } catch (e) {}
  g.clearRect(0, 0, c.width, c.height);
  setTimeout(run, 1000);
}
run();
</script></body></html>"#;

const CURSOR_PAGE: &str = include_str!("cursor_page.html");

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

#[derive(Default)]
struct Channels {
    overlay: Shared,
    cursor: Shared,
}

pub struct BrowserSource {
    shared: Arc<Channels>,
}

impl BrowserSource {
    /// Serves on 127.0.0.1 only, so the overlay never leaves this PC.
    pub fn start() -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, PORT))
            .with_context(|| format!("port {PORT} is taken"))?;
        let shared = Arc::new(Channels::default());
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
        self.shared.overlay.viewers.load(Ordering::Relaxed) > 0
    }

    pub fn cursor_watched(&self) -> bool {
        self.shared.cursor.viewers.load(Ordering::Relaxed) > 0
    }

    /// `opacity` scales the whole frame, like the screen overlay's; `monitor` is its size and
    /// `at` the frame's top-left on it.
    pub fn send(&self, pixmap: &Pixmap, opacity: f32, monitor: (u32, u32), at: (i32, i32)) {
        let a = crate::render::alpha_u8(opacity);
        let mut bytes = Vec::with_capacity(24 + pixmap.data().len());
        bytes.extend_from_slice(&pixmap.width().to_le_bytes());
        bytes.extend_from_slice(&pixmap.height().to_le_bytes());
        bytes.extend_from_slice(&monitor.0.to_le_bytes());
        bytes.extend_from_slice(&monitor.1.to_le_bytes());
        bytes.extend_from_slice(&at.0.to_le_bytes());
        bytes.extend_from_slice(&at.1.to_le_bytes());
        straight(pixmap, a, &mut bytes);
        publish(&self.shared.overlay, bytes);
    }

    /// Where the cursor effects are now, as the cursor page reads it.
    pub fn send_cursor(&self, state: &str) {
        let mut line = state.as_bytes().to_vec();
        line.push(b'\n');
        if *self.shared.cursor.frame.lock().unwrap().bytes != line {
            publish(&self.shared.cursor, line);
        }
    }
}

/// Straight-alpha RGBA, with the alpha scaled by `a` of 255.
fn straight(pixmap: &Pixmap, a: u32, bytes: &mut Vec<u8>) {
    for p in pixmap.pixels() {
        let c = p.demultiply();
        bytes.extend_from_slice(&[
            c.red(),
            c.green(),
            c.blue(),
            (c.alpha() as u32 * a / 255) as u8,
        ]);
    }
}

fn publish(shared: &Shared, bytes: Vec<u8>) {
    let mut frame = shared.frame.lock().unwrap();
    frame.seq += 1;
    frame.bytes = Arc::new(bytes);
    shared.changed.notify_all();
}

fn serve(mut stream: TcpStream, channels: &Channels) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    // Small frames must leave at once, not wait for the previous one to be acknowledged.
    let _ = stream.set_nodelay(true);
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
        "/" | "/cursor" => {
            let page = if path == "/" { PAGE } else { CURSOR_PAGE };
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                page.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(page.as_bytes());
        }
        "/frames" | "/cursor-frames" => {
            let shared = if path == "/frames" {
                &channels.overlay
            } else {
                &channels.cursor
            };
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
    // A reloaded page resets the connection: that is an error here, not an empty read.
    let closed = match stream.peek(&mut probe) {
        Ok(n) => n == 0,
        Err(e) => e.kind() != std::io::ErrorKind::WouldBlock,
    };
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
        assert!(get("/cursor", &host).contains("/cursor-frames"));

        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, PORT)).unwrap();
        write!(s, "GET /frames HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
        while !source.watched() {
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut pixmap = Pixmap::new(2, 1).unwrap();
        pixmap.fill(tiny_skia::Color::from_rgba8(255, 0, 0, 128));
        source.send(&pixmap, 1.0, (100, 50), (3, 4));
        let mut got = Vec::new();
        let mut buf = [0u8; 512];
        let body = loop {
            let n = s.read(&mut buf).unwrap();
            got.extend_from_slice(&buf[..n]);
            if let Some(i) = got.windows(4).position(|w| w == b"\r\n\r\n")
                && got.len() >= i + 4 + 32
            {
                break i + 4;
            }
        };
        let frame = &got[body..body + 32];
        let header: Vec<u8> = [2u32, 1, 100, 50, 3, 4]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        assert_eq!(&frame[..24], &header[..]);
        assert_eq!(frame[24], 255, "straight alpha, not premultiplied");
        assert_eq!(frame[27], 128);

        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, PORT)).unwrap();
        write!(s, "GET /cursor-frames HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
        while !source.cursor_watched() {
            std::thread::sleep(Duration::from_millis(5));
        }
        source.send_cursor(r#"{"w":100}"#);
        let mut got = String::new();
        while !got.ends_with(
            "{\"w\":100}
",
        ) {
            let n = s.read(&mut buf).unwrap();
            assert!(n > 0, "closed early");
            got.push_str(&String::from_utf8_lossy(&buf[..n]));
        }
    }

    #[test]
    fn an_aborted_page_gives_its_place_back() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let mut page = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let mut server = listener.accept().unwrap().0;
        server.write_all(b"unread").unwrap();
        std::thread::sleep(Duration::from_millis(50));
        page.flush().unwrap();
        assert!(!peer_closed(&server), "still there");
        // Dropping with unread data resets the connection, as a reloaded OBS page does.
        drop(page);
        std::thread::sleep(Duration::from_millis(50));
        assert!(peer_closed(&server));
    }
}
