//! Local mock server, temp folders and a throw-away minisign key. Nothing here leaves 127.0.0.1.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use blake2::{Blake2b512, Digest};
use ed25519_dalek::{Signer, SigningKey};

use crate::{AppIdentity, Channel, Context, Endpoints, Log, Paths, Roots};

#[derive(Debug, Clone)]
pub struct Request {
    pub path: String,
    pub headers: Vec<(String, String)>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
}

pub struct Reply {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn json(status: u16, body: impl Into<String>) -> Self {
        Self { status, headers: vec![("Content-Type", "application/json".into())], body: body.into().into_bytes() }
    }

    pub fn bytes(body: &[u8]) -> Self {
        Self { status: 200, headers: vec![], body: body.to_vec() }
    }

    pub fn redirect(to: &str) -> Self {
        Self { status: 302, headers: vec![("Location", to.into())], body: vec![] }
    }
}

pub struct Mock {
    pub url: String,
    seen: Arc<Mutex<Vec<Request>>>,
}

impl Mock {
    pub fn start(respond: impl Fn(&Request) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                serve(stream, &log, &respond);
            }
        });
        Self { url, seen }
    }

    /// An address nobody listens on.
    pub fn closed() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        Self { url: format!("http://{}", listener.local_addr().unwrap()), seen: Arc::default() }
    }

    pub fn requests(&self) -> Vec<Request> {
        self.seen.lock().unwrap().clone()
    }
}

fn serve(mut stream: TcpStream, seen: &Mutex<Vec<Request>>, respond: &impl Fn(&Request) -> Reply) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut first = String::new();
    if reader.read_line(&mut first).unwrap_or(0) == 0 {
        return;
    }
    let mut parts = first.split_whitespace().map(str::to_owned);
    let path = parts.nth(1).unwrap();
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let Some((key, value)) = line.trim_end().split_once(':') else { break };
        headers.push((key.to_lowercase(), value.trim().to_owned()));
    }
    let length = headers.iter().find(|(k, _)| k == "content-length").map_or(0, |(_, v)| v.parse().unwrap());
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    let request = {
        let mut seen = seen.lock().unwrap();
        let request = Request { path, headers };
        seen.push(request.clone());
        request
    };
    let reply = respond(&request);
    let mut head = format!("HTTP/1.1 {} X\r\nConnection: close\r\n", reply.status);
    if !reply.headers.iter().any(|(k, _)| *k == "Content-Length") {
        head.push_str(&format!("Content-Length: {}\r\n", reply.body.len()));
    }
    for (key, value) in &reply.headers {
        head.push_str(&format!("{key}: {value}\r\n"));
    }
    let _ = stream.write_all(format!("{head}\r\n").as_bytes());
    let _ = stream.write_all(&reply.body);
}

pub fn paths(root: &Path) -> Paths {
    Paths::resolve(&Roots::under(root))
}

pub fn context(mock: &Mock) -> Context {
    context_with_log(mock, Log::new("Z:/no-such-folder"), "2.6.0", Channel::Stable)
}

pub fn context_with_log(mock: &Mock, log: Log, version: &str, channel: Channel) -> Context {
    let endpoints = Endpoints {
        site: mock.url.clone(),
        manifests: format!("{}/desktop/scalio", mock.url),
    };
    Context { app: AppIdentity::new(version, channel), endpoints, log }
}

pub struct TestKey {
    secret: SigningKey,
    id: [u8; 8],
}

impl TestKey {
    /// A fixed test key; `seed` tells keys apart.
    pub fn new(seed: u8) -> Self {
        Self { secret: SigningKey::from_bytes(&[seed; 32]), id: [seed; 8] }
    }

    /// Same key id as another key, to show that the id alone proves nothing.
    pub fn with_id_of(mut self, other: &Self) -> Self {
        self.id = other.id;
        self
    }

    /// The .pub file as minisign writes it.
    pub fn public_key(&self) -> String {
        let raw = [b"Ed", self.id.as_slice(), self.secret.verifying_key().as_bytes()].concat();
        format!("untrusted comment: minisign public key (test)\n{}\n", STANDARD.encode(raw))
    }

    pub fn sign(&self, file: &[u8]) -> String {
        self.sign_message(b"ED", &Blake2b512::digest(file))
    }

    pub fn sign_legacy(&self, file: &[u8]) -> String {
        self.sign_message(b"Ed", file)
    }

    fn sign_message(&self, algorithm: &[u8], message: &[u8]) -> String {
        let comment = "timestamp:1765000000\tfile:test-setup.exe";
        let signature = self.secret.sign(message).to_bytes();
        let line = [algorithm, self.id.as_slice(), signature.as_slice()].concat();
        let global = self.secret.sign(&[signature.as_slice(), comment.as_bytes()].concat()).to_bytes();
        format!(
            "untrusted comment: signature from minisign secret key\n{}\ntrusted comment: {comment}\n{}\n",
            STANDARD.encode(line),
            STANDARD.encode(global)
        )
    }
}
