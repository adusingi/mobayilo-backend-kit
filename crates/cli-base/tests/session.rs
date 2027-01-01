//! What a command of a product can do with the session.
#![allow(clippy::unwrap_used)]

mod common;

use cli_base::testkit::Fake;
use cli_base::{ApiCall, Entry, View};
use common::{Server, TOKEN, good, program};

#[test]
fn a_view_gets_only_plain_text() {
    let server = Server::new(vec![good(r#"{"title":"a\u001b[2J\n\u202eok: b"}"#)]);
    let show = Entry::new("show", "Show it", |session, _| {
        let data = session.call(&ApiCall::get("/x"), false)?;
        session.output().print(&data, |data, _| {
            let title = data["title"].as_str().unwrap_or_default();
            View::new(format!("title: {title}")).note(title)
        })
    });
    let result = Fake::new().run(&program(&server.address).command(show), ["files", "show"]);
    assert_eq!(result.stdout, "title: a[2J ok: b\n");
    assert_eq!(result.stderr, "a[2J ok: b\n");
}

#[test]
fn a_call_stays_on_the_server() {
    let (server, other) = (Server::new(vec![good("{}")]), Server::new(vec![good("{}")]));
    let host = other.address.trim_start_matches("http://").to_owned();
    // After the address of the server, this would be a name and another host.
    for target in [format!("@{host}/x"), format!("x@{host}/x")] {
        let go = Entry::new("go", "Go", move |session, _| {
            session.call(&ApiCall::get(target.as_str()), true).map(drop)
        });
        let fake = Fake::new().variable("FILES_TOKEN", TOKEN);
        let result = fake.run(&program(&server.address).command(go), ["files", "go"]);
        assert_eq!(result.exit, 1, "{result:?}");
        assert!(result.stderr.contains("(internal_error)"));
    }
    assert!(other.requests().is_empty());
}
