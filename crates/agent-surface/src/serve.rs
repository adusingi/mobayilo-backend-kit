//! The one entry point of a host: [`Registry::handle`] answers every path
//! of the agent surface, and [`Registry::target`] says which tool a request
//! calls, so that the host can decide about the caller first.

use crate::http::{Admission, Answer, Context, Request, Response};
use crate::registry::Registry;
use crate::rest::{self, Route, route};
use crate::tool::ToolDef;

impl<B: ?Sized> Registry<B> {
    /// Answer `req` when its path belongs to the agent surface: the MCP or
    /// A2A endpoint, the discovery documents, or a path under the API
    /// prefix.
    /// `None` for any other path, which the host answers itself.
    pub async fn handle(&self, req: &Request, cx: &Context<'_, B>) -> Option<Answer> {
        let p = &self.service.paths;
        let path = req.path.as_str();
        if path == p.mcp {
            return Some(crate::mcp::handle(self, req, cx).await);
        }
        if path == p.a2a {
            return Some(crate::a2a::handle(self, req, cx).await);
        }
        if [p.openapi, p.utcp, p.agent_card, p.llms].contains(&path) {
            let response = self.document(req, cx.admission);
            return Some(Answer {
                response,
                report: None,
            });
        }
        if path == p.api || path.starts_with(&format!("{}/", p.api)) {
            return Some(rest::handle(self, req, cx).await);
        }
        None
    }

    /// The tool that `req` calls: the tool of its REST route, the tool named
    /// by an MCP `tools/call` request, or the skill of an A2A `SendMessage`,
    /// read as the dispatcher reads it. `None` for anything else (a
    /// notification runs nothing).
    #[must_use]
    pub fn target(&self, req: &Request) -> Option<&'static ToolDef<B>> {
        if req.path == self.service.paths.mcp {
            return crate::mcp::target(self, &req.body);
        }
        if req.path == self.service.paths.a2a {
            return crate::a2a::target(self, &req.body);
        }
        match route(self.tools, &req.method, &req.path) {
            Route::Tool(tool, _) => Some(tool),
            _ => None,
        }
    }

    /// A discovery document: public, open CORS, cached for an hour.
    fn document(&self, req: &Request, admission: &Admission) -> Response {
        let p = &self.service.paths;
        let res = match req.method.as_str() {
            "OPTIONS" => Response::empty(204)
                .header("access-control-allow-methods", "GET, HEAD, OPTIONS")
                .header("access-control-allow-headers", "Content-Type")
                .header("access-control-max-age", "86400"),
            // Only a rate limit refuses a document: it needs no credential.
            "GET" | "HEAD" => match admission {
                Admission::RateLimited { .. } => {
                    rest::refusal(admission).map_or_else(|| Response::empty(429), |(_, res)| res)
                }
                _ => {
                    let origin = req.origin.as_str();
                    let path = req.path.as_str();
                    let res = if path == p.llms {
                        Response::empty(200)
                            .header("content-type", "text/plain; charset=utf-8")
                            .with_body(self.llms_txt(origin).into_bytes())
                    } else if path == p.utcp {
                        Response::json(200, &self.utcp_manual(origin))
                    } else if path == p.agent_card {
                        Response::json(200, &self.agent_card(origin))
                    } else {
                        Response::json(200, &self.openapi(origin))
                    };
                    let res = res.header("cache-control", "public, max-age=3600");
                    if req.method == "HEAD" {
                        res.with_body(Vec::new())
                    } else {
                        res
                    }
                }
            },
            _ => Response::empty(405).header("allow", "GET, HEAD, OPTIONS"),
        };
        res.header("access-control-allow-origin", "*")
    }
}
