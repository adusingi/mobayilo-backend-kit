//! The `curl` line of `llms.txt`, sent through the router: it must give
//! back the tool's example input. So what an agent copies from the guide
//! is checked, not a request that the checker builds with its own rule.

use super::views::Documents;
use crate::registry::Registry;
use crate::rest::{Route, build_input, route};
use crate::tool::ToolDef;

/// Check the `llms.txt` request of `t` against the router.
pub(super) fn check<B: ?Sized>(
    registry: &Registry<B>,
    t: &'static ToolDef<B>,
    d: &Documents,
    problems: &mut Vec<String>,
) {
    let n = t.name;
    let Some(words) = curl_line(&d.llms, n).and_then(shell_words) else {
        problems.push(format!(
            "{n}: llms.txt has no curl line that the shell reads"
        ));
        return;
    };
    let Some(call) = Call::of(&words, &d.origin) else {
        problems.push(format!(
            "{n}: the llms.txt curl line is not a call on the origin"
        ));
        return;
    };
    let (path, query) = call.target.split_once('?').unwrap_or((&call.target, ""));
    let query: Vec<(String, String)> = form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .collect();
    let Route::Tool(found, params) = route(registry.tools, &call.method, path) else {
        problems.push(format!(
            "{n}: llms.txt shows {} {path}, which reaches no tool",
            call.method
        ));
        return;
    };
    if found.name != n {
        problems.push(format!(
            "{n}: llms.txt shows {path}, which reaches {}",
            found.name
        ));
        return;
    }
    let example = t.example_input();
    match build_input(found, &params, &query, call.body.as_bytes()) {
        Ok(input) if input == example => {}
        Ok(input) => problems.push(format!(
            "{n}: the llms.txt request builds {input}, not the example {example}"
        )),
        Err(e) => problems.push(format!(
            "{n}: REST refuses the llms.txt request: {}",
            e.message
        )),
    }
}

/// What a `curl` command line asks for.
pub(super) struct Call {
    pub method: String,
    /// Path and query, without the origin.
    pub target: String,
    /// The `-H` values, in order.
    pub headers: Vec<String>,
    pub body: String,
}

impl Call {
    /// Read `curl -s [-X M] URL [-H H]… [-d BODY]`; `None` for another form
    /// or a URL outside `origin`.
    pub(super) fn of(words: &[String], origin: &str) -> Option<Self> {
        let mut words = words.iter();
        if words.next()? != "curl" {
            return None;
        }
        let (mut method, mut url, mut body) = ("GET".to_owned(), None, String::new());
        let mut headers = Vec::new();
        while let Some(w) = words.next() {
            match w.as_str() {
                "-s" => {}
                "-X" => words.next()?.clone_into(&mut method),
                "-H" => headers.push(words.next()?.clone()),
                "-d" => words.next()?.clone_into(&mut body),
                _ if url.is_none() => url = Some(w.strip_prefix(origin)?.to_owned()),
                _ => return None,
            }
        }
        Some(Self {
            method,
            target: url?,
            headers,
            body,
        })
    }
}

/// The `sh` code block after the heading of `tool`.
fn curl_line<'a>(llms: &'a str, tool: &str) -> Option<&'a str> {
    sh_block_after(llms, &format!("### {tool}\n"))
}

/// The first `sh` code block after `marker`.
pub(super) fn sh_block_after<'a>(llms: &'a str, marker: &str) -> Option<&'a str> {
    let section = llms.split_once(marker)?.1;
    let code = section.split_once("```sh\n")?.1;
    Some(code.split_once("\n```")?.0)
}

/// The words of a POSIX shell line with quotes and backslashes, but no
/// expansion (a `$` inside double quotes stays as it is): enough for the
/// lines that `llms.txt` writes. `None` for an
/// open quote or a character that the shell would read as an operator.
pub(super) fn shell_words(line: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' => words.extend(word.take()),
            '\'' => {
                let w = word.get_or_insert_default();
                loop {
                    match chars.next()? {
                        '\'' => break,
                        c => w.push(c),
                    }
                }
            }
            '"' => {
                let w = word.get_or_insert_default();
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => w.push(chars.next()?),
                        c => w.push(c),
                    }
                }
            }
            '\\' => word.get_or_insert_default().push(chars.next()?),
            '\n' | ';' | '&' | '|' | '<' | '>' | '(' | ')' | '`' | '$' => return None,
            c => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    Some(words)
}
