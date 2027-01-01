//! A real HTTP server on this computer, and a small program that calls it.
#![allow(dead_code, clippy::unwrap_used)]

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cli_base::clap::{Arg, ArgAction};
use cli_base::testkit::{Fake, Run};
use cli_base::{ApiCall, App, Entry, Program, Table, View};

/// A token of the tests.
pub const TOKEN: &str = "files_Ab12SECRETSECRETSECRETSECRET99";
/// What may be shown of it.
pub const SHOWN: &str = "files_Ab12…";

/// A server that gives each request the next answer, the last one again and
/// again, and keeps the requests.
pub struct Server {
    pub address: String,
    requests: Arc<Mutex<Vec<String>>>,
}

impl Server {
    /// A server with these raw HTTP answers.
    pub fn new(answers: Vec<String>) -> Self {
        Self::with(move |stream, number| {
            let answer = answers.get(number).or(answers.last()).unwrap();
            let _ = stream.write_all(answer.as_bytes());
        })
    }

    /// A server that answers with `answer`.
    pub fn with(answer: impl Fn(&mut TcpStream, usize) + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&requests);
        std::thread::spawn(move || {
            for (number, stream) in listener.incoming().enumerate() {
                let mut stream = stream.unwrap();
                let request = read(&mut stream);
                kept.lock().unwrap().push(request);
                answer(&mut stream, number);
            }
        });
        Self { address, requests }
    }

    /// The requests up to now, head and body.
    pub fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

/// One whole request as text.
fn read(stream: &mut TcpStream) -> String {
    let timeout = Some(Duration::from_secs(5));
    stream.set_read_timeout(timeout).unwrap();
    let mut bytes = Vec::new();
    let mut byte = [0];
    while !bytes.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|n| n == 1) {
        bytes.push(byte[0]);
    }
    let head = String::from_utf8(bytes).unwrap();
    let size = head
        .lines()
        .find_map(|l| {
            l.to_lowercase()
                .strip_prefix("content-length: ")?
                .parse()
                .ok()
        })
        .unwrap_or(0);
    let mut body = vec![0; size];
    stream.read_exact(&mut body).unwrap();
    head + &String::from_utf8(body).unwrap()
}

/// An HTTP answer with more header lines (each with `\r\n`).
pub fn answer_with(status: u16, headers: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status} X\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

pub fn answer(status: u16, body: &str) -> String {
    answer_with(status, "", body)
}

/// A success envelope around `data`.
pub fn good(data: &str) -> String {
    answer(200, &format!("{{\"success\":true,\"data\":{data}}}"))
}

/// An error envelope.
pub fn refusal(status: u16, code: &str, message: &str) -> String {
    let error = serde_json::json!({ "code": code, "message": message });
    let body = serde_json::json!({ "success": false, "error": error });
    answer(status, &body.to_string())
}

/// The program of the tests, with `server` as its default server.
pub fn app(server: &str) -> App {
    App {
        name: "files",
        version: "1.2.3",
        about: "Keep files and give each one a link",
        server: Box::leak(server.to_owned().into_boxed_str()),
        server_variable: "FILES_SERVER",
        token_variable: "FILES_TOKEN",
        token_prefix: "files_",
        token_page: "/settings/tokens",
        token_route: Some("/api/v1/token"),
        website: Some("https://files.example.com/docs"),
        issues: Some("https://files.example.com/issues"),
    }
}

pub fn program(server: &str) -> Program {
    with_app(app(server))
}

pub fn with_app(app: App) -> Program {
    let yes = Arg::new("yes").long("yes").action(ArgAction::SetTrue);
    let dry_run = Arg::new("dry-run")
        .long("dry-run")
        .action(ArgAction::SetTrue);
    Program::new(app)
        .group("sites", "Manage the sites")
        .command(
            Entry::new("list", "List the files", |session, _| {
                let data = session.call(&ApiCall::get("/api/v1/files?limit=2"), false)?;
                session.output().print(&data, |data, layout| {
                    let mut table = Table::new(["ID", "TITLE", "LINK"]);
                    for file in data["files"].as_array().into_iter().flatten() {
                        let cell = |name: &str| file[name].as_str().unwrap_or_default();
                        table = table.row([cell("id"), cell("title"), cell("link")]);
                    }
                    View::new(table.render(layout)).note(format!("Total: {}", data["total"]))
                })
            })
            .reads()
            .needs_token(false)
            .output(serde_json::json!({ "type": "object" }))
            .example("files list"),
        )
        .command(
            Entry::new("rename", "Rename a file", |session, args| {
                let title = args.get_one::<String>("title").unwrap();
                let call = ApiCall {
                    method: "PATCH",
                    target: "/api/v1/files/1".to_owned(),
                    body: Some(serde_json::json!({ "title": title }).to_string()),
                    repeatable: false,
                };
                if args.get_flag("dry-run") {
                    return session.dry_run(&call, true);
                }
                let data = session.call(&call, true)?;
                session.output().print(&data, |_, _| View::new("Renamed"))
            })
            .changes()
            .needs_token(true)
            .output(serde_json::json!({ "type": "object" }))
            .arg(Arg::new("id").required(true))
            .arg(Arg::new("title").long("title").required(true))
            .arg(dry_run)
            .example("files rename 1 --title \"A castle\""),
        )
        .command(
            Entry::new("sites delete", "Delete a site", |session, args| {
                session.confirm("Delete the site blog?", args.get_flag("yes"))?;
                let call = ApiCall {
                    method: "DELETE",
                    target: "/api/v1/sites/blog".to_owned(),
                    body: None,
                    repeatable: false,
                };
                let data = session.call(&call, true)?;
                session.output().print(&data, |_, _| View::new("Deleted"))
            })
            .removes()
            .needs_token(true)
            .output(serde_json::json!({ "type": "null" }))
            .arg(yes)
            .example("files sites delete --yes"),
        )
}

/// Runs `line` (split at spaces) with `fake`, and `server` as the default.
pub fn run(fake: &Fake, server: &str, line: &str) -> Run {
    fake.run(&program(server), line.split(' '))
}

/// `text` as JSON.
pub fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}: {text:?}"))
}
