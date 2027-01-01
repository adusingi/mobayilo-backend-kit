//! A real HTTP server on this computer that answers from a registry, and the
//! programs that `add_tools` makes from the same registry.
#![allow(dead_code, clippy::unwrap_used)]

pub mod notes;
pub mod odd;
/// The neutral registry of `agent-surface`: the same file, not a copy.
#[path = "../../../agent-surface/tests/common/mod.rs"]
pub mod surface;

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use agent_cli::{ToolCommand, add_tools};
use agent_surface::{Admission, Answer, Context, Registry, Request, Response};
use cli_base::testkit::{Fake, Run, example_args};
use cli_base::{App, Program};
use serde_json::Value;

/// A token that may do everything.
pub const TOKEN: &str = "files_GOODSECRETSECRETSECRET";
/// A token that may not call the tool.
pub const READ_ONLY: &str = "files_READSECRETSECRETSECRET";
/// A token with too many requests.
pub const TOO_MANY: &str = "files_MANYSECRETSECRETSECRET";

/// A server that keeps the requests.
pub struct Server {
    pub address: String,
    requests: Arc<Mutex<Vec<Request>>>,
}

impl Server {
    /// The neutral registry, with its items in memory.
    pub fn items() -> Self {
        Self::new(|| {
            let memory = surface::Memory::new(50);
            move |request: &Request, admission: &Admission| {
                let backend: &dyn surface::registry::Catalog = &memory;
                answer(&surface::REGISTRY, backend, request, admission)
            }
        })
    }

    /// The registry of this crate. `cursor` is the cursor that it sends.
    pub fn notes(cursor: &str) -> Self {
        let cursor = cursor.to_owned();
        Self::new(move || {
            move |request: &Request, admission: &Admission| {
                let backend = notes::Board(cursor.clone());
                answer(&notes::REGISTRY, &backend, request, admission)
            }
        })
    }

    /// Every answer has this JSON text as its data.
    pub fn raw(data: &str) -> Self {
        let body = format!("{{\"success\":true,\"data\":{data}}}");
        Self::new(move || {
            move |_: &Request, _: &Admission| Answer {
                response: Response {
                    status: 200,
                    headers: Vec::new(),
                    body: body.clone().into_bytes(),
                },
                report: None,
            }
        })
    }

    /// Reads each request and closes the connection without an answer.
    pub fn closing() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                read(&mut stream.unwrap());
            }
        });
        Self {
            address,
            requests: Arc::default(),
        }
    }

    fn new<H>(make: impl FnOnce() -> H + Send + 'static) -> Self
    where
        H: Fn(&Request, &Admission) -> Answer,
    {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&requests);
        std::thread::spawn(move || {
            let handle = make();
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let request = read(&mut stream);
                kept.lock().unwrap().push(request.clone());
                let answer = handle(&request, &admission(&request)).response;
                let mut head = format!("HTTP/1.1 {} X\r\nConnection: close\r\n", answer.status);
                for (name, value) in &answer.headers {
                    head.push_str(&format!("{name}: {value}\r\n"));
                }
                head.push_str(&format!("Content-Length: {}\r\n\r\n", answer.body.len()));
                let _ = stream.write_all(&[head.as_bytes(), &answer.body].concat());
            }
        });
        Self { address, requests }
    }

    /// The requests up to now.
    pub fn requests(&self) -> Vec<Request> {
        self.requests.lock().unwrap().clone()
    }

    /// The JSON body of the last request.
    pub fn last_body(&self) -> Value {
        json(std::str::from_utf8(&self.requests().last().unwrap().body).unwrap())
    }

    /// The path and the query of the last request.
    pub fn last_target(&self) -> String {
        let last = self.requests().pop().unwrap();
        if last.query.is_empty() {
            return last.path;
        }
        format!("{}?{}", last.path, last.query)
    }
}

fn answer<B: ?Sized>(
    registry: &Registry<B>,
    backend: &B,
    request: &Request,
    admission: &Admission,
) -> Answer {
    let context = Context {
        backend,
        admission,
        allowed_origins: &[],
    };
    surface::block_on(registry.handle(request, &context)).unwrap()
}

/// What a host decides from the token.
fn admission(request: &Request) -> Admission {
    let header = request.header("authorization");
    match header.map(|value| value.trim_start_matches("Bearer ")) {
        None => Admission::Anonymous,
        Some(TOKEN) => Admission::Allowed,
        Some(READ_ONLY) => Admission::Forbidden,
        Some(TOO_MANY) => Admission::RateLimited {
            retry_after_secs: 7,
        },
        Some(_) => Admission::Unauthorized {
            challenge: "Bearer".to_owned(),
        },
    }
}

fn read(stream: &mut TcpStream) -> Request {
    let mut bytes = Vec::new();
    let mut byte = [0];
    while !bytes.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|n| n == 1) {
        bytes.push(byte[0]);
    }
    let head = String::from_utf8(bytes).unwrap();
    let mut lines = head.lines();
    let mut first = lines.next().unwrap().split(' ');
    let (method, target) = (first.next().unwrap(), first.next().unwrap());
    let mut request = Request::new(method, "https://catalog.test", target);
    for (name, value) in lines.filter_map(|line| line.split_once(": ")) {
        request = request.with_header(name, value);
    }
    let size = request
        .header("content-length")
        .map_or(0, |v| v.parse().unwrap());
    let mut body = vec![0; size];
    stream.read_exact(&mut body).unwrap();
    request.with_body(body)
}

/// The data of the program, with `server` as the default server.
pub fn app(server: &str) -> App {
    App {
        name: "files",
        version: "1.2.3",
        about: "Keep files and notes",
        server: Box::leak(server.to_owned().into_boxed_str()),
        server_variable: "FILES_SERVER",
        token_variable: "FILES_TOKEN",
        token_prefix: "files_",
        token_page: "/settings/tokens",
        token_route: None,
        website: None,
        issues: None,
    }
}

/// The program with a command for each tool of the neutral registry.
pub fn items(server: &str, commands: &[ToolCommand]) -> Program {
    add_tools(Program::new(app(server)), &surface::REGISTRY, commands)
}

/// The program with a command for each tool of the registry of this crate.
pub fn notes(server: &str, commands: &[ToolCommand]) -> Program {
    let program = Program::new(app(server)).group("notes", "Read and change the notes");
    add_tools(program, &notes::REGISTRY, commands)
}

/// A computer with this token in the keychain for `server`.
pub fn with_token(server: &Server, token: &str) -> Fake {
    Fake::new().token(&server.address, token)
}

/// Runs `line`, which is read as a shell does.
pub fn run(fake: &Fake, program: &Program, line: &str) -> Run {
    fake.run(program, example_args("files", line).unwrap())
}

/// `text` as JSON.
pub fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}: {text:?}"))
}
