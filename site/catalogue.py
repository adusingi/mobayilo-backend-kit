"""The areas of the kit and the status of each crate: the one list that the home
page cards and the sidebar of every crate page are built from.

status: "released" (in the tag, has a page under /crates/<name>/),
        "progress" (in crates/ on main, not tagged: links to its folder on GitHub),
        "planned"  (no code yet: a name and one neutral line, never a link).
A new area or crate is one more entry here; the layout does not change.
"""

AREAS = [
    {"name": "Identity", "key": "id", "crates": [
        {"name": "passwordless-auth", "status": "released",
         "line": "Let your user sign in using a code or a link."},
        {"name": "passwordless-email", "status": "released",
         "line": "To write the sign-in email sent to the user."},
        {"name": "api-tokens", "status": "released",
         "line": "Give your users API keys, stored safely."},
    ]},
    {"name": "Messaging", "key": "@", "crates": [
        {"name": "mail-delivery", "status": "released",
         "line": "Send email with ZeptoMail, or with Mailpit while you build."},
        {"name": "newsletter", "status": "released",
         "line": "A newsletter list: people subscribe, confirm by email, and unsubscribe."},
    ]},
    {"name": "Payments", "key": "$", "crates": [
        {"name": "stripe-protocol", "status": "released",
         "line": "Check that a message really comes from Stripe."},
        {"name": "topup-payments", "status": "released",
         "line": "Sell credit. It is added once and taken back on a refund."},
        {"name": "subscription-payments", "status": "released",
         "line": "Monthly subscriptions: know if a customer has access."},
    ]},
    {"name": "Traffic", "key": "≤", "crates": [
        {"name": "rate-limit", "status": "released",
         "line": "Limit how many requests each user or app can make."},
    ]},
    {"name": "Agents", "key": ">_", "crates": [
        {"name": "agent-surface", "status": "released",
         "line": "Describe your tools once. AI agents use them through REST, MCP, UTCP and Agent to Agent (A2A)."},
        {"name": "agent-activity", "status": "released",
         "line": "Keep a record of what an agent did, so that its owner can read it."},
        {"name": "cli-base", "status": "released",
         "line": "What every command line needs: output, errors, the token, login and status."},
        {"name": "agent-cli", "status": "released",
         "line": "One command for each tool of agent-surface, with a dry run and tables."},
    ]},
    {"name": "Cloudflare", "key": "{ }", "crates": [
        {"name": "worker-host", "status": "released",
         "line": "Connect the other crates to a Cloudflare Worker: database, limits, requests and mail."},
    ]},
    {"name": "Forms", "key": "[ ]", "crates": [
        {"name": "forms", "status": "released",
         "line": "Contact forms, newsletter sign-up and other public forms, with spam protection."},
    ]},
]

# The order of the crate pages (also the order of their "Next" cards).
CRATE_PAGES = [c["name"] for a in AREAS for c in a["crates"] if c["status"] == "released"]
