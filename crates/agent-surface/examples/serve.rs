//! Serve the neutral test registry on `127.0.0.1:<port>` for the conformance
//! scripts in `conformance/`. A test server only: one request per
//! connection, no TLS, std only.
//!
//! `Authorization: Bearer test-token` is an allowed caller; any other bearer
//! token is refused; no header is anonymous.
//!
//! ```sh
//! cargo run -p agent-surface --example serve -- 8794
//! ```
#![allow(missing_docs)]

#[path = "../tests/common/registry.rs"]
mod registry;
#[path = "../tests/common/types.rs"]
mod types;

use std::future::Future;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::pin::pin;
use std::task::{Context as TaskContext, Poll, Waker};

use agent_surface::{Admission, Context, MAX_BODY_BYTES, Request, Response};
use registry::{Catalog, Memory, REGISTRY};

fn main() -> std::io::Result<()> {
    let port = std::env::args().nth(1).unwrap_or_else(|| "8794".into());
    let listener = TcpListener::bind(format!("127.0.0.1:{port}"))?;
    println!("serving the test registry on http://127.0.0.1:{port}");
    for stream in listener.incoming() {
        if let Err(e) = serve(stream?, &port) {
            eprintln!("connection failed: {e}");
        }
    }
    Ok(())
}

fn serve(stream: TcpStream, port: &str) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or("GET"), parts.next().unwrap_or("/"));
    let mut req = Request::new(method, &format!("http://127.0.0.1:{port}"), target);
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            req = req.with_header(name.trim(), value.trim());
        }
    }
    let length: usize = req
        .header("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; length.min(MAX_BODY_BYTES + 1)];
    reader.read_exact(&mut body)?;
    req.body = body;
    let res = answer(&req);
    write(stream, &res)
}

fn answer(req: &Request) -> Response {
    let (admission, cap) = match req.header("authorization") {
        None => (Admission::Anonymous, 5),
        Some("Bearer test-token") => (Admission::Allowed, 50),
        Some(_) => (
            Admission::Unauthorized {
                challenge: "Bearer error=\"invalid_token\"".into(),
            },
            5,
        ),
    };
    let memory = Memory::new(cap);
    let backend: &dyn Catalog = &memory;
    let cx = Context {
        backend,
        admission: &admission,
        allowed_origins: &[],
    };
    match block_on(REGISTRY.handle(req, &cx)) {
        Some(answer) => {
            if let Some(report) = answer.report {
                eprintln!("report: {report:?}");
            }
            answer.response
        }
        None => Response::empty(404),
    }
}

fn write(mut stream: TcpStream, res: &Response) -> std::io::Result<()> {
    write!(stream, "HTTP/1.1 {} \r\n", res.status)?;
    for (name, value) in &res.headers {
        write!(stream, "{name}: {value}\r\n")?;
    }
    write!(
        stream,
        "content-length: {}\r\nconnection: close\r\n\r\n",
        res.body.len()
    )?;
    stream.write_all(&res.body)?;
    stream.flush()
}

/// Run a future that never waits (the backend is in memory).
fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut cx = TaskContext::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(out) = future.as_mut().poll(&mut cx) {
            return out;
        }
    }
}
