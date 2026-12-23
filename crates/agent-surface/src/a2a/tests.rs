//! The random source of the identifiers: when it fails, the answer is
//! `-32603` and the tool does not run.
#![allow(clippy::unwrap_used)]

use crate::fixtures::registry;

use std::future::Future;
use std::pin::pin;
use std::task::{Context as TaskContext, Poll, Waker};

use serde_json::{Value, json};

use crate::{Admission, Context, Request};
use registry::{Catalog, Memory, REGISTRY};

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut cx = TaskContext::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(out) = future.as_mut().poll(&mut cx) {
            return out;
        }
    }
}

fn broken(_: &mut [u8]) -> Result<(), ()> {
    Err(())
}

fn send(memory: &Memory, parts: Value, fill: super::Fill) -> Value {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "SendMessage",
        "params": { "message": { "messageId": "m", "role": "ROLE_USER", "parts": parts } } });
    let req = Request::new("POST", "https://catalog.test", "/a2a")
        .with_header("A2A-Version", "1.0")
        .with_body(body.to_string());
    let backend: &dyn Catalog = memory;
    let cx = Context {
        backend,
        admission: &Admission::Allowed,
        allowed_origins: &[],
    };
    let answer = block_on(super::handle_with(&REGISTRY, &req, &cx, fill));
    assert_eq!(answer.response.status, 200);
    serde_json::from_slice(&answer.response.body).unwrap()
}

#[test]
fn a_failing_random_source_runs_no_tool() {
    let memory = Memory::new(50);
    let save = json!([{ "data": { "skill": "save_item",
        "input": { "id": 7, "slug": "plane", "title": "Plane", "tags": [] } } }]);
    let v = send(&memory, save.clone(), broken);
    assert_eq!(v["error"]["code"], -32603, "{v}");
    assert!(
        memory.items.borrow().iter().all(|i| i.id != 7),
        "save_item ran"
    );
    let v = send(&memory, json!([{ "text": "hi" }]), broken);
    assert_eq!(v["error"]["code"], -32603, "{v}");
    // The same message with the host's random source runs.
    let v = send(&memory, save, super::answer::host_random);
    assert_eq!(
        v["result"]["task"]["status"]["state"],
        "TASK_STATE_COMPLETED"
    );
}
