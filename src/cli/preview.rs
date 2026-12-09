//! Loopback-only live preview. It never exposes arbitrary files or executes
//! arbitrary author JavaScript. Opt-in component programs run only in the
//! bounded compile-time interpreter. The last good document survives errors.
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::parser::load_document_tracked;
use crate::plugin::PluginRegistry;
use crate::renderer::{render_html_document, render_pdf_document};
use crate::layout::LayoutCache;
use cosmic_text::FontSystem;
use super::PreviewFormat;

const MAX_HEADER: usize = 8192;
const MAX_DOCUMENT: usize = 64 * 1024 * 1024;
const DOCUMENT_CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'; frame-ancestors 'self'";
const SHELL_CSP: &str = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; frame-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

const SHELL: &str = r#"<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Sifr preview</title>
<style>
*{box-sizing:border-box}body{margin:0;display:flex;flex-direction:column;min-height:100dvh;font:14px system-ui,sans-serif;color:#25272b;background:#f4f4f5}
header{display:flex;align-items:center;gap:1rem;justify-content:space-between;padding:.8rem 1rem;background:white;border-bottom:1px solid #d4d4d8}
#status{white-space:pre-wrap;overflow-wrap:anywhere;text-align:end;color:#555b66;max-width:75%}
#status[data-error]{color:#a61b1b}iframe{display:block;flex:1;min-height:80dvh;width:100%;border:0;background:white}
</style></head><body>
<header><strong>Sifr · Live preview</strong><a href="/document" target="_blank" rel="noopener noreferrer">Open document</a><span id="status" role="status" aria-live="polite">Loading…</span></header>
<iframe id="document" title="Document preview" sandbox src="/document"></iframe>
<script>
let revision=null;
const status=document.getElementById('status');
const frame=document.getElementById('document');
async function update(){
  try{
    const response=await fetch('/state',{cache:'no-store'});
    if(!response.ok) throw new Error('Preview request failed');
    const state=await response.text();
    const boundary=state.indexOf('\n');
    const next=state.slice(0,boundary);
    const error=state.slice(boundary+1);
    if(revision!==null && next!==revision) frame.src='/document';
    revision=next;
    status.textContent=error || 'Up to date';
    status.toggleAttribute('data-error',Boolean(error));
  } catch {
    status.textContent='Preview connection lost';
    status.toggleAttribute('data-error',true);
  } finally { setTimeout(update,750); }
}
update();
</script></body></html>"#;

type Stamp = super::FileStamp;

struct State {
    input: PathBuf,
    dependencies: Vec<(PathBuf, Stamp)>,
    content: Option<Vec<u8>>,
    format: PreviewFormat,
    allow_scripts: bool,
    fonts: Option<FontSystem>,
    layout: LayoutCache,
    revision: u64,
    error: Option<String>,
}

impl State {
    fn new(input: &Path, format: PreviewFormat, allow_scripts: bool) -> Self {
        let fonts = (format == PreviewFormat::Pdf).then(|| {
            let mut fonts = FontSystem::new();
            if Path::new("fonts").exists() { fonts.db_mut().load_fonts_dir("fonts"); }
            fonts
        });
        let mut state = Self {
            input: input.to_owned(), dependencies: Vec::new(), content: None,
            revision: 0, error: None, format, allow_scripts, fonts, layout: LayoutCache::default(),
        };
        state.refresh();
        state
    }

    fn refresh(&mut self) {
        // Retry unsuccessful builds even if a previously missing include is
        // not yet in the successful dependency set.
        if self.content.is_some() && self.error.is_none()
            && self.dependencies.iter().all(|(path, stamp)| super::file_stamp(path) == *stamp) {
            return;
        }
        let build = (|| {
            let (doc, scripts) = load_document_tracked(&self.input, &PluginRegistry::new().with_script_components(self.allow_scripts))?;
            let content = match self.format {
                PreviewFormat::Html => render_html_document(&doc)?.into_bytes(),
                PreviewFormat::Pdf => {
                    let fonts = self.fonts.as_mut().ok_or("Missing preview fonts")?;
                    let (pages, _) = self.layout.update(&doc, fonts)?;
                    render_pdf_document(&doc, pages, fonts)?
                }
            };
            if content.len() > MAX_DOCUMENT {
                return Err("Preview exceeds the 64 MiB document limit".to_owned());
            }
            Ok::<_, String>((doc.watched_files, content, scripts))
        })();
        match build {
            Ok((mut files, content, scripts)) => {
                files.push(self.input.clone());
                files.sort();
                files.dedup();
                self.dependencies = files.into_iter().map(|path| {
                    let stamp = super::dependency_stamp(&path, &scripts);
                    (path, stamp)
                }).collect();
                if self.content.as_deref() != Some(content.as_slice()) {
                    self.content = Some(content);
                    self.revision = self.revision.wrapping_add(1);
                }
                self.error = None;
            }
            Err(error) => {
                self.error = Some(error.chars().take(2048).collect());
            }
        }
    }

    fn status(&self) -> String {
        format!("{}\n{}", self.revision, self.error.as_deref().unwrap_or(""))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route { Shell, Document, State, Missing }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RequestError { BadRequest, Forbidden, MethodNotAllowed }

fn route(request: &str, expected_host: &str) -> Result<Route, RequestError> {
    if !request.ends_with("\r\n\r\n") { return Err(RequestError::BadRequest); }
    let mut lines = request.split("\r\n");
    let first = lines.next().ok_or(RequestError::BadRequest)?;
    let mut fields = first.split_ascii_whitespace();
    let method = fields.next().ok_or(RequestError::BadRequest)?;
    let path = fields.next().ok_or(RequestError::BadRequest)?;
    let version = fields.next().ok_or(RequestError::BadRequest)?;
    if fields.next().is_some() || !matches!(version, "HTTP/1.1" | "HTTP/1.0") {
        return Err(RequestError::BadRequest);
    }
    if method != "GET" { return Err(RequestError::MethodNotAllowed); }
    let mut host = None;
    for line in lines.take_while(|line| !line.is_empty()) {
        let (name, value) = line.split_once(':').ok_or(RequestError::BadRequest)?;
        if name.eq_ignore_ascii_case("host") && host.replace(value.trim()).is_some() {
            return Err(RequestError::BadRequest);
        }
        if name.eq_ignore_ascii_case("transfer-encoding")
            || (name.eq_ignore_ascii_case("content-length") && value.trim() != "0") {
            return Err(RequestError::BadRequest);
        }
    }
    // Reject DNS-rebinding and other hostnames even on a loopback listener.
    if host != Some(expected_host) { return Err(RequestError::Forbidden); }
    Ok(match path {
        "/" => Route::Shell,
        "/document" => Route::Document,
        "/state" => Route::State,
        _ => Route::Missing,
    })
}

fn read_header(stream: &mut TcpStream) -> std::io::Result<Option<String>> {
    let mut bytes = Vec::with_capacity(1024);
    let mut buf = [0u8; 1024];
    while bytes.len() < MAX_HEADER {
        let limit = (MAX_HEADER - bytes.len()).min(buf.len());
        let n = stream.read(&mut buf[..limit])?;
        if n == 0 { return Ok(None); }
        bytes.extend_from_slice(&buf[..n]);
        if let Some(index) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            return Ok(std::str::from_utf8(&bytes[..index + 4]).ok().map(str::to_owned));
        }
    }
    Ok(None)
}

fn send(stream: &mut TcpStream, status: &str, content_type: &str, body: &str, csp: &str) -> std::io::Result<()> {
    send_bytes(stream, status, &format!("{content_type}; charset=utf-8"), body.as_bytes(), csp)
}

fn send_bytes(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8], csp: &str) -> std::io::Result<()> {
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: {csp}\r\n\r\n", body.len())?;
    stream.write_all(body)
}

fn handle(stream: &mut TcpStream, state: &mut State, host: &str) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(1)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    let request = read_header(stream)?;
    let request = request.as_deref().ok_or(RequestError::BadRequest).and_then(|request| route(request, host));
    match request {
        Ok(Route::Shell) => {
            // Native PDF viewers are disabled inside sandboxed iframes in
            // some browsers. Only the generated PDF uses an unsandboxed frame;
            // authored HTML retains sandboxing and the restrictive CSP.
            if state.format == PreviewFormat::Pdf {
                let shell = SHELL.replace(" sandbox src=", " src=");
                send(stream, "200 OK", "text/html", &shell, SHELL_CSP)
            } else { send(stream, "200 OK", "text/html", SHELL, SHELL_CSP) }
        }
        Ok(Route::Document) => {
            if let Some(bytes) = state.content.as_deref() {
                let mime = match state.format { PreviewFormat::Html => "text/html; charset=utf-8", PreviewFormat::Pdf => "application/pdf" };
                send_bytes(stream, "200 OK", mime, bytes, DOCUMENT_CSP)
            } else {
                send(stream, "200 OK", "text/html", "<!DOCTYPE html><html><body><p>No successful build yet. Correct the source and save it.</p></body></html>", DOCUMENT_CSP)
            }
        }
        Ok(Route::State) => {
            state.refresh();
            send(stream, "200 OK", "text/plain", &state.status(), DOCUMENT_CSP)
        }
        Ok(Route::Missing) => send(stream, "404 Not Found", "text/plain", "Not found", DOCUMENT_CSP),
        Err(RequestError::Forbidden) => send(stream, "403 Forbidden", "text/plain", "Invalid preview host", DOCUMENT_CSP),
        Err(RequestError::MethodNotAllowed) => send(stream, "405 Method Not Allowed", "text/plain", "GET only", DOCUMENT_CSP),
        Err(RequestError::BadRequest) => send(stream, "400 Bad Request", "text/plain", "Invalid request", DOCUMENT_CSP),
    }
}

pub(super) fn serve(input: &Path, port: u16, format: PreviewFormat, allow_scripts: bool) -> Result<(), String> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .map_err(|e| format!("Cannot bind local preview: {e}"))?;
    let host = listener.local_addr().map_err(|e| e.to_string())?.to_string();
    let mut state = State::new(input, format, allow_scripts);
    println!("Sifr preview: http://{host}/");
    std::io::stdout().flush().map_err(|e| e.to_string())?;
    for connection in listener.incoming() {
        match connection {
            Ok(mut stream) => {
                if let Err(error) = handle(&mut stream, &mut state, &host) {
                    eprintln!("Preview request: {error}");
                }
            }
            Err(error) => eprintln!("Preview connection: {error}"),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_routes_accept_only_exact_local_host_and_fixed_paths() {
        let host = "127.0.0.1:8787";
        let request = |path| format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n");
        assert_eq!(route(&request("/"), host), Ok(Route::Shell));
        assert_eq!(route(&request("/document"), host), Ok(Route::Document));
        assert_eq!(route(&request("/state"), host), Ok(Route::State));
        assert_eq!(route(&request("/../secret.sifr"), host), Ok(Route::Missing));
        assert_eq!(route("GET / HTTP/1.1\r\nHost: external.example\r\n\r\n", host), Err(RequestError::Forbidden));
        assert_eq!(route(&format!("POST / HTTP/1.1\r\nHost: {host}\r\n\r\n"), host), Err(RequestError::MethodNotAllowed));
        assert_eq!(route(&format!("GET / HTTP/1.1\r\nHost: {host}\r\nHost: other\r\n\r\n"), host), Err(RequestError::BadRequest));
    }
}
