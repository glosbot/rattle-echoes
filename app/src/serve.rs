// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Just enough HTTP for a browser on the same computer: one question on each connection, one answer.

use crate::answer::{Answer, answer};
use crate::work::Work;
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

/// Bytes. The settings of a design are far shorter.
const LONGEST: usize = 1 << 18;
/// How long a browser may take to say what it wants, and to take a piece of the answer.
const PATIENCE: Duration = Duration::from_secs(20);
/// Connections at a time. A browser opens about six. The next ones wait until the computer's queue is full.
const MOST: usize = 64;

/// The page, open on this computer.
pub struct App {
    listener: TcpListener,
    port: u16,
    work: Arc<Work>,
}

/// What a browser asks.
#[derive(Debug, Default)]
pub(crate) struct Request {
    pub method: String,
    pub path: String,
    /// The names in small letters.
    headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl App {
    /// Opens the page on this port, or on any free one for 0. No other computer can reach it. The files of a design go
    /// into a folder of its name in `folder`; fonts are looked for in `fonts` first, then in those of the system.
    pub fn open(port: u16, folder: PathBuf, fonts: Vec<String>) -> Result<App> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let port = listener.local_addr()?.port();
        Ok(App { listener, port, work: Arc::new(Work::new(folder, fonts)) })
    }

    /// Where the page is.
    pub fn address(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// Answers until the program is ended. A connection that breaks ends only itself.
    pub fn run(&self) -> Result<()> {
        let open = Arc::new(());
        loop {
            let (stream, _) = self.listener.accept()?;
            while Arc::strong_count(&open) > MOST {
                thread::sleep(Duration::from_millis(5));
            }
            let (work, port, one) = (Arc::clone(&self.work), self.port, Arc::clone(&open));
            // Its result says whether the browser was still there. If not, nobody is left to tell.
            thread::Builder::new().spawn(move || {
                let _ = talk(stream, port, &work);
                drop(one);
            })?;
        }
    }
}

fn talk(mut stream: TcpStream, port: u16, work: &Arc<Work>) -> Result<()> {
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let answer = match read(&mut stream) {
        Ok(request) => match refusal(&request, port) {
            Some(why) => Answer::text(403, why),
            None => answer(&request, work),
        },
        Err(error) if error.kind() == ErrorKind::InvalidData => Answer::text(400, &error.to_string()),
        Err(error) => return Err(error),
    };
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'self' 'unsafe-inline' blob: data:\r\n",
        answer.status,
        if answer.status < 400 { "OK" } else { "No" },
        answer.kind,
        answer.body.len(),
    );
    if let Some(name) = &answer.name {
        head += &format!("Content-Disposition: attachment; filename=\"{name}\"\r\n");
    }
    stream.write_all(format!("{head}\r\n").as_bytes())?;
    stream.write_all(&answer.body)?;
    stream.flush()
}

/// Why a question is not answered. A page of somebody else that is open in the same browser can send questions here too:
/// one that reaches us under another name, or that would start a build, is not ours.
fn refusal(request: &Request, port: u16) -> Option<&'static str> {
    let ours = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    let host = request.header("host").unwrap_or_default();
    if !ours.iter().any(|name| name == host) {
        return Some("this page answers only as 127.0.0.1 or localhost");
    }
    // A browser lets no foreign page send this header.
    if request.method != "GET" && request.header("x-page") != Some("yes") {
        return Some("only the page itself may do that");
    }
    match request.header("origin") {
        Some(origin) if origin != format!("http://{host}") => Some("only the page itself may ask"),
        _ => None,
    }
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }
}

fn wrong(what: &str) -> Error {
    Error::new(ErrorKind::InvalidData, what.to_string())
}

fn read(stream: &mut impl Read) -> Result<Request> {
    let mut bytes = Vec::new();
    let mut piece = [0; 4096];
    let mut more = |bytes: &mut Vec<u8>| -> Result<()> {
        let size = stream.read(&mut piece)?;
        if size == 0 {
            return Err(Error::new(ErrorKind::UnexpectedEof, "the browser went away"));
        }
        bytes.extend_from_slice(&piece[..size]);
        if bytes.len() > LONGEST { Err(wrong("too long")) } else { Ok(()) }
    };
    let end = loop {
        if let Some(end) = bytes.windows(4).position(|four| four == b"\r\n\r\n") {
            break end;
        }
        more(&mut bytes)?;
    };
    let head = String::from_utf8(bytes[..end].to_vec()).map_err(|_| wrong("not a text"))?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (method, path) = (first.next().unwrap_or_default(), first.next().unwrap_or_default());
    let mut request = Request { method: method.to_string(), path: path.to_string(), ..Request::default() };
    for line in lines {
        let (name, value) = line.split_once(':').ok_or_else(|| wrong("a header without a name"))?;
        request.headers.push((name.to_ascii_lowercase(), value.trim().to_string()));
    }
    let size = match request.header("content-length") {
        Some(size) => size.parse::<usize>().ok().filter(|size| *size <= LONGEST).ok_or_else(|| wrong("too long"))?,
        None => 0,
    };
    while bytes.len() < end + 4 + size {
        more(&mut bytes)?;
    }
    request.body = bytes[end + 4..end + 4 + size].to_vec();
    Ok(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(text: &str) -> Request {
        read(&mut text.as_bytes()).expect("a question")
    }

    #[test]
    fn a_question_is_read_with_what_comes_behind_it() {
        let request =
            asked("POST /build HTTP/1.1\r\nHost: 127.0.0.1:4180\r\nX-Page: yes\r\nContent-Length: 2\r\n\r\n{}...");
        assert_eq!(
            (request.method.as_str(), request.path.as_str(), request.body.as_slice()),
            ("POST", "/build", &b"{}"[..])
        );
        assert_eq!(refusal(&request, 4180), None);
        assert!(refusal(&request, 4181).is_some());
    }

    #[test]
    fn other_pages_are_not_answered() {
        let refused = |text: &str| refusal(&asked(text), 80).is_some();
        assert!(!refused("GET / HTTP/1.1\r\nHost: localhost:80\r\n\r\n"));
        assert!(refused("GET / HTTP/1.1\r\nHost: elsewhere.example:80\r\n\r\n"));
        assert!(refused("GET / HTTP/1.1\r\n\r\n"));
        assert!(refused("POST /build HTTP/1.1\r\nHost: localhost:80\r\n\r\n"));
        assert!(refused("GET / HTTP/1.1\r\nHost: localhost:80\r\nOrigin: http://elsewhere.example\r\n\r\n"));
    }

    #[test]
    fn nonsense_and_too_much_are_errors() {
        let kind = |text: &str| read(&mut text.as_bytes()).map_err(|error| error.kind()).err();
        assert_eq!(kind("GET / HTTP/1.1\r\nHost"), Some(ErrorKind::UnexpectedEof));
        assert_eq!(kind("GET / HTTP/1.1\r\nHost\r\n\r\n"), Some(ErrorKind::InvalidData));
        assert_eq!(kind("POST / HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n"), Some(ErrorKind::InvalidData));
        assert_eq!(kind(&"a".repeat(LONGEST + 1)), Some(ErrorKind::InvalidData));
    }
}
