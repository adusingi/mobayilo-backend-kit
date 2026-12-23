//! Test helpers: the neutral registry, a host, and request builders.
#![allow(dead_code, clippy::unwrap_used)]

pub mod a2a;
pub mod registry;
pub mod types;

use std::future::Future;
use std::pin::pin;
use std::task::{Context as TaskContext, Poll, Waker};

use agent_surface::mcp::MODERN_VERSION;
use agent_surface::{Admission, Answer, Context, Request};
use serde_json::{Value, json};

pub use registry::{Memory, REGISTRY};

/// The origin of every test request.
pub const ORIGIN: &str = "https://catalog.test";

/// Run a future that never waits (the test backend is in memory).
pub fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut cx = TaskContext::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(out) = future.as_mut().poll(&mut cx) {
            return out;
        }
    }
}

/// A host: the backend of one caller and the host's decision about it.
pub struct Host {
    /// The backend.
    pub backend: Memory,
    /// The decision.
    pub admission: Admission,
    /// More browser origins for MCP.
    pub origins: Vec<&'static str>,
}

impl Host {
    /// An anonymous caller (page cap 5).
    pub fn anonymous() -> Self {
        Self {
            backend: Memory::new(5),
            admission: Admission::Anonymous,
            origins: Vec::new(),
        }
    }

    /// A caller with an accepted token (page cap 50).
    pub fn allowed() -> Self {
        Self {
            backend: Memory::new(50),
            admission: Admission::Allowed,
            origins: Vec::new(),
        }
    }

    /// A caller refused with `admission`.
    pub fn refused(admission: Admission) -> Self {
        Self {
            admission,
            ..Self::anonymous()
        }
    }

    /// The answer to `req`; panics for a path outside the surface.
    pub fn send(&self, req: &Request) -> Answer {
        self.try_send(req).unwrap()
    }

    /// The answer to `req`, if the surface answers it.
    pub fn try_send(&self, req: &Request) -> Option<Answer> {
        let backend: &dyn registry::Catalog = &self.backend;
        let cx = Context {
            backend,
            admission: &self.admission,
            allowed_origins: &self.origins,
        };
        block_on(REGISTRY.handle(req, &cx))
    }

    /// A request with no body.
    pub fn call(&self, method: &str, target: &str) -> Answer {
        self.send(&Request::new(method, ORIGIN, target))
    }

    /// Send to the MCP endpoint: the status, the JSON body (`null` when
    /// empty) and the answer.
    pub fn mcp(&self, req: &Request) -> (u16, Value, Answer) {
        let answer = self.send(req);
        let v = serde_json::from_slice(&answer.response.body).unwrap_or(Value::Null);
        (answer.response.status, v, answer)
    }
}

/// The JSON body of an answer.
pub fn body(answer: &Answer) -> Value {
    serde_json::from_slice(&answer.response.body).unwrap()
}

/// A POST to `/mcp` with this raw body.
pub fn post(body: &str) -> Request {
    Request::new("POST", ORIGIN, "/mcp")
        .with_header("content-type", "application/json")
        .with_header("accept", "application/json, text/event-stream")
        .with_body(body.as_bytes().to_vec())
}

/// A legacy request (no `_meta`, no protocol header).
pub fn legacy(method: &str, params: Value) -> Request {
    post(&json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string())
}

/// A modern request with matching headers.
pub fn modern(method: &str, mut params: Value) -> Request {
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": MODERN_VERSION,
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": { "name": "test-client", "version": "1" },
    });
    let name = params["name"].as_str().map(str::to_owned);
    let body = json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params });
    let mut req = post(&body.to_string())
        .with_header("MCP-Protocol-Version", MODERN_VERSION)
        .with_header("Mcp-Method", method);
    if let Some(name) = name {
        req = req.with_header("Mcp-Name", &name);
    }
    req
}

/// A legacy `tools/call` of `name` with `arguments`.
pub fn call(name: &str, arguments: Value) -> Request {
    legacy(
        "tools/call",
        json!({ "name": name, "arguments": arguments }),
    )
}

/// A REST request with a JSON body.
pub fn json_request(method: &str, target: &str, body: &Value) -> Request {
    Request::new(method, ORIGIN, target)
        .with_header("content-type", "application/json")
        .with_body(body.to_string().into_bytes())
}
