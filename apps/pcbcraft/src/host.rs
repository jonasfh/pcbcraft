//! What the desktop app offers the assistant: a way to send HTTP requests and the system keychain.
//!
//! Context: `pcbcraft_ui_egui::Host` carries both into the window; the browser build passes
//! neither. Nothing here runs until the user presses Test or sends a message.
//! Rules: redirects are never followed (a redirect is an error, so a key cannot travel on);
//! replies are read up to [`MAX_REPLY`] bytes; error text never includes request headers.
//! Do not: log a request, a header or a key.

use pcbcraft_assistant::{
    HttpFn, HttpRequest, HttpResponse, KeptIn, Key, ModelKeyStore, Pixels, USER_CANCELLED,
};
use pcbcraft_ui_egui::Copied;
use std::io::Read;
use std::sync::Arc;
use std::time::Duration;
use ureq::http::{Method, Request};

/// Most bytes of a reply read.
const MAX_REPLY: u64 = 16 * 1024 * 1024;
/// The keychain service name.
const SERVICE: &str = "PCBCraft assistant";

/// The host the window gets.
pub fn host() -> pcbcraft_ui_egui::Host {
    pcbcraft_ui_egui::Host {
        http: Some(http()),
        transport: None,
        keys: Some(Arc::new(Keychain)),
        clipboard: Some(Arc::new(copied)),
    }
}

/// The files or the picture on the system's clipboard.
fn copied() -> Copied {
    let Ok(mut clipboard) = arboard::Clipboard::new() else {
        return Copied::default();
    };
    let files = clipboard.get().file_list().unwrap_or_default();
    let picture = if files.is_empty() {
        clipboard.get_image().ok().and_then(|picture| {
            Some(Pixels {
                width: picture.width.try_into().ok()?,
                height: picture.height.try_into().ok()?,
                rgba: picture.bytes.into_owned(),
            })
        })
    } else {
        None
    };
    Copied { files, picture }
}

fn new_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into()
}

fn http() -> HttpFn {
    let shared = new_agent();
    Arc::new(move |request: &HttpRequest| {
        if request.cancel.is_some() {
            send_cancellable(request)
        } else {
            send(&shared, request)
        }
    })
}

fn send_cancellable(request: &HttpRequest) -> Result<HttpResponse, String> {
    if request.user_cancelled() {
        return Err(USER_CANCELLED.into());
    }
    let agent = new_agent();
    let (tx, rx) = std::sync::mpsc::channel();
    let work = request.clone();
    let worker_agent = agent.clone();
    let handle = std::thread::spawn(move || {
        let _ = tx.send(send(&worker_agent, &work));
    });
    loop {
        if request.user_cancelled() {
            agent.clone().shutdown();
            match rx.recv_timeout(Duration::from_millis(500)) {
                Ok(result) => {
                    let _ = handle.join();
                    return finish_or_cancel(request, result);
                }
                Err(_) => {
                    drop(handle);
                    return Err(USER_CANCELLED.into());
                }
            }
        }
        match rx.try_recv() {
            Ok(result) => return finish_or_cancel(request, result),
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                return finish_or_cancel(request, Err("The request ended early.".into()));
            }
        }
    }
}

fn finish_or_cancel(
    request: &HttpRequest,
    result: Result<HttpResponse, String>,
) -> Result<HttpResponse, String> {
    if request.user_cancelled() {
        return Err(USER_CANCELLED.into());
    }
    result
}

fn send(agent: &ureq::Agent, request: &HttpRequest) -> Result<HttpResponse, String> {
    if request.user_cancelled() {
        return Err(USER_CANCELLED.into());
    }
    let method = Method::from_bytes(request.method.as_bytes())
        .map_err(|_| "That HTTP method is not supported.".to_string())?;
    let mut builder = Request::builder().method(method).uri(&request.url);
    for (name, value) in &request.headers {
        builder = builder.header(name, value);
    }
    let empty: &[u8] = &[];
    let payload: &[u8] = request.body.as_deref().unwrap_or(empty);
    let http_request = builder.body(payload).map_err(|e| e.to_string())?;
    let timeout = Duration::from_secs(request.timeout_s.max(1));
    let response = agent
        .run(
            agent
                .configure_request(http_request)
                .timeout_global(Some(timeout))
                .build(),
        )
        .map_err(|e| transport_error(request, &e))?;
    let status = response.status().as_u16();
    if let Some(out) = &request.stream_out {
        let (_, mut body) = response.into_parts();
        let mut reader = body.with_config().limit(MAX_REPLY).reader().take(MAX_REPLY);
        let mut buf = [0u8; 8192];
        loop {
            if request.user_cancelled() {
                return Err(USER_CANCELLED.into());
            }
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    out.send(Ok(pcbcraft_assistant::HttpStreamPart::Chunk(
                        buf[..n].to_vec(),
                    )))
                    .map_err(|_| "The stream ended early.".to_string())?;
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        out.send(Ok(pcbcraft_assistant::HttpStreamPart::End { status }))
            .map_err(|_| "The stream ended early.".to_string())?;
        return Ok(HttpResponse::with_status(status, Vec::new()));
    }
    let mut headers = Vec::new();
    for name in ["content-type", "content-length", "mcp-session-id"] {
        if let Some(value) = response.headers().get(name).and_then(|v| v.to_str().ok()) {
            headers.push((name.to_string(), value.to_string()));
        }
    }
    let mut body = Vec::new();
    let (_, mut reply_body) = response.into_parts();
    let mut reader = reply_body
        .with_config()
        .limit(MAX_REPLY)
        .reader()
        .take(MAX_REPLY);
    let mut buf = [0u8; 8192];
    loop {
        if request.user_cancelled() {
            return Err(USER_CANCELLED.into());
        }
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => body.extend_from_slice(&buf[..n]),
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(HttpResponse {
        status,
        headers,
        body,
    })
}

/// A short sentence for a failure to reach the server.
fn transport_error(request: &HttpRequest, e: &ureq::Error) -> String {
    if request.user_cancelled() {
        return USER_CANCELLED.into();
    }
    match e {
        ureq::Error::HostNotFound => "The address could not be found.".into(),
        ureq::Error::ConnectionFailed => "The server did not answer.".into(),
        ureq::Error::Io(_) | ureq::Error::Timeout(_) => "The connection broke or timed out.".into(),
        ureq::Error::StatusCode(code) => format!("The server answered {code}."),
        _ => "The request failed.".into(),
    }
}

/// The system keychain, one entry per connection.
struct Keychain;

impl Keychain {
    fn entry(id: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(SERVICE, id).map_err(|e| e.to_string())
    }
}

/// Contract: crates/assistant/src/provider.rs
impl ModelKeyStore for Keychain {
    fn get(&self, name: &str) -> Result<Option<Key>, String> {
        match Self::entry(name)?.get_password() {
            Ok(secret) => Ok(Some(Key::new(&secret))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn set(&self, name: &str, key: &str) -> Result<(), String> {
        Self::entry(name)?
            .set_password(key)
            .map_err(|e| e.to_string())
    }

    fn clear(&self, name: &str) -> Result<(), String> {
        match Self::entry(name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }

    fn kept_in(&self) -> KeptIn {
        KeptIn::SystemKeychain
    }
}

#[cfg(test)]
mod cancel_tests {
    use super::*;
    use std::io::Read;
    use std::net::{TcpListener, TcpStream};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::channel;
    use std::thread;
    use std::time::Duration;

    /// A server that accepts one connection, reads the request, and sends nothing back.
    fn silent_url() -> Result<(String, std::sync::mpsc::Receiver<TcpStream>), String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let url = format!(
            "http://{}/",
            listener.local_addr().map_err(|e| e.to_string())?
        );
        let (tx, rx) = channel();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 256];
                // Hand the stream to the test only after the client has sent its request,
                // so Stop is not pressed before ureq is blocked waiting for a reply.
                if stream.read(&mut buf).is_ok() {
                    let _ = tx.send(stream);
                }
            }
        });
        Ok((url, rx))
    }

    #[test]
    fn cancel_ends_a_silent_request_before_the_server_answers() -> Result<(), String> {
        let (url, server_conn) = silent_url()?;
        let stop = Arc::new(AtomicBool::new(false));
        let request = HttpRequest {
            method: "GET",
            url,
            headers: Vec::new(),
            body: None,
            timeout_s: 120,
            stream_out: None,
            cancel: Some(stop.clone()),
        };
        let http = http();
        let (tx, rx) = channel();
        thread::spawn(move || {
            let _ = tx.send(http(&request));
        });
        let mut server = server_conn
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "the client never sent a request".to_string())?;
        match rx.try_recv() {
            Ok(early) => {
                return Err(format!("the host returned before Stop: {early:?}"));
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                return Err("the host dropped the result channel".into());
            }
        }
        stop.store(true, Ordering::Relaxed);
        let started = pcbcraft_clock::instant_now();
        let got = rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "the host did not return".to_string())?;
        assert_eq!(
            got.as_ref().err().map(|s| s.as_str()),
            Some(USER_CANCELLED),
            "got {got:?}"
        );
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "took {:?}",
            started.elapsed()
        );
        server
            .set_read_timeout(Some(Duration::from_secs(2)))
            .map_err(|e| e.to_string())?;
        let mut byte = [0u8; 1];
        match server.read(&mut byte) {
            Ok(0) => Ok(()),
            Ok(_) => Err("the server still had data after Stop".into()),
            Err(e)
                if e.kind() == std::io::ErrorKind::ConnectionReset
                    || e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                Ok(())
            }
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {
                Err("the connection stayed open after Stop".into())
            }
            Err(e) => Err(e.to_string()),
        }
    }
}
