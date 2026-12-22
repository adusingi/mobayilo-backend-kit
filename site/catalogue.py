"""The areas of the kit and the status of each crate: the one list that the home
page cards and the sidebar of every crate page are built from.

status: "released" (in the tag, has a page under /crates/<name>/),
        "progress" (in crates/ on main, not tagged: links to its folder on GitHub),
        "planned"  (no code yet: a name and one neutral line, never a link).
A new area or crate is one more entry here; the layout does not change.
"""

AREAS = [
    {"name": "Identity", "key": "id", "note": "Who is calling.", "crates": [
        {"name": "passwordless-auth", "status": "released",
         "line": "Sign-in by email with a 6-digit code and a link, sessions and sign-out."},
        {"name": "passwordless-email", "status": "released",
         "line": "The sign-in email, with the code and the link or with the link only."},
        {"name": "api-tokens", "status": "progress",
         "line": "API keys with a readable prefix, stored only as a digest."},
    ]},
    {"name": "Messaging", "key": "@", "note": "Mail out.", "crates": [
        {"name": "mail-delivery", "status": "released",
         "line": "One request for the ZeptoMail HTTP API, or Mailpit in development. Never SMTP."},
    ]},
    {"name": "Payments", "key": "$", "note": "Stripe, verified first.", "crates": [
        {"name": "stripe-protocol", "status": "released",
         "line": "Webhook signature check on the raw body, before anything is parsed."},
        {"name": "topup-payments", "status": "released",
         "line": "One-time credit: credited at most once, taken back on a refund or dispute."},
        {"name": "subscription-payments", "status": "released",
         "line": "Monthly subscriptions: decide on a fresh lookup, one access rule."},
    ]},
    {"name": "Traffic", "key": "≤", "note": "How much, how often.", "crates": [
        {"name": "rate-limit", "status": "progress",
         "line": "Rate limits per caller; the counter is the host's, for example the Cloudflare binding."},
    ]},
    {"name": "Agents", "key": ">_", "note": "Tools for AI agents.", "crates": [
        {"name": "agent-surface", "status": "progress",
         "line": "One tool registry for REST, OpenAPI, MCP, UTCP, an A2A card and llms.txt."},
    ]},
    {"name": "Forms", "key": "[ ]", "note": "Input from people.", "crates": [
        {"name": "forms", "status": "planned", "line": "Not started."},
    ]},
]

# The order of the crate pages (also the order of their "Next" cards).
CRATE_PAGES = [c["name"] for a in AREAS for c in a["crates"] if c["status"] == "released"]
