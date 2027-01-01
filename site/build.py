#!/usr/bin/env python3
"""Build the site of mobayilo-backend-kit into site/dist/ (Python standard library only).

    python3 site/build.py          build, then check every internal link
    python3 site/build.py --check  only check the links of an existing site/dist/

One layout (src/layout.html) wraps each page body (src/home.html, src/404.html,
src/crates/<name>.html). Facts that also live elsewhere in the repository (the e2e
count, the route timings, the Wasm sizes, the review verdicts) are read from those
files at build time, so the site never holds a second copy. The build fails on a
fact it cannot find, on an unknown {{placeholder}} and on a broken internal link.
"""
import html
import os
import re
import shutil
import sys
from pathlib import Path

SITE = Path(__file__).resolve().parent
ROOT = SITE.parent
SRC, STATIC, DIST = SITE / "src", SITE / "static", SITE / "dist"
REPO = "https://github.com/adusingi/mobayilo-backend-kit"
TAG = "v0.7.0"
sys.dont_write_bytecode = True
sys.path.insert(0, str(SITE))
from catalogue import AREAS, CRATE_PAGES  # noqa: E402  (site/catalogue.py)


def fail(message):
    sys.exit(f"build.py: {message}")


def read(path):
    return path.read_text(encoding="utf-8")


# --- Facts read from the repository -------------------------------------------------

def starter_facts():
    text = read(ROOT / "examples/worker-starter/README.md")
    e2e = re.search(r"\*\*(\d+) of (\d+) checks passed\*\*", text)
    if not e2e:
        fail("examples/worker-starter/README.md: no '**N of N checks passed**'")
    routes = re.findall(r"^\s*\| `([A-Z]+ /[^`]*)` \(([^)]*)\) \| ([\d.]+ µs) \| ([\d.]+ µs) \|", text, re.M)
    if not routes:
        fail("examples/worker-starter/README.md: no route timing table")
    sizes = dict(
        (name, (raw, gz))
        for name, raw, gz in re.findall(r"^\| Baseline \+ `([a-z-]+)` \| [\d ]+ B \((\+[\d.]+ KB)\) \| [\d ]+ B \((\+[\d.]+ KB)\) \|", text, re.M)
    )
    if not sizes:
        fail("examples/worker-starter/README.md: no Wasm size rows")
    return {"e2e": f"{e2e.group(1)} of {e2e.group(2)}", "routes": routes, "sizes": sizes}


def review_label(verdicts, path):
    """A plain label for a review: the released crates its verdict table names, in the
    order of the catalogue ("passwordless-auth, mail-delivery and passwordless-email").
    The titles of the review files use internal words (tickets, rounds), so they are
    not shown on the site."""
    order = [c["name"] for a in AREAS for c in a["crates"]]
    names = sorted((c for c in verdicts if c in order), key=order.index)
    if not names:
        fail(f"{path.name}: its verdict table names no crate of catalogue.py")
    return names[0] if len(names) == 1 else ", ".join(names[:-1]) + " and " + names[-1]


def reviews():
    """Every independent review (not the records of fixes), with its verdict per crate."""
    found = []
    for path in sorted((ROOT / "docs/rust-crates/reviews").glob("*.md")):
        if path.stem.endswith("-fixes"):
            continue
        text = read(path)
        verdicts = {}
        for crate, verdict in re.findall(r"^\| `([a-z-]+)` \| \*\*(.+?)\*\*", text, re.M):
            verdicts.setdefault(crate, verdict.rstrip(". "))
        fixes = path.with_name(path.stem.split("-")[0] + "-fixes.md")
        found.append({"id": path.stem.split("-")[0], "file": path.name, "label": review_label(verdicts, path),
                      "verdicts": verdicts, "fixes": fixes.name if fixes.exists() else None})
    if not found:
        fail("docs/rust-crates/reviews/: no review")
    return found


def unreleased(crate):
    log = ROOT / "crates" / crate / "CHANGELOG.md"
    return log.exists() and "## Unreleased" in read(log)


# --- Generated pieces --------------------------------------------------------------

def esc(text):
    return html.escape(text, quote=True)


def badge(status):
    return {"released": f'<span class="badge badge-rel">{TAG}</span>',
            "progress": '<span class="badge badge-wip">in progress</span>',
            "planned": '<span class="badge badge-plan">planned</span>'}[status]


def crate_href(crate):
    if crate["status"] == "released":
        return f"/crates/{crate['name']}/"
    if crate["status"] == "progress":
        return f"{REPO}/tree/main/crates/{crate['name']}"
    return None


def areas():
    """The areas of the start page: one card per area, one line per crate."""
    cards = []
    for area in AREAS:
        crates = []
        for crate in area["crates"]:
            href = crate_href(crate)
            label = esc(crate["name"])
            name = f'<a class="crate-name" href="{href}">{label}</a>' if href else f'<span class="crate-name">{label}</span>'
            planned = " crate-planned" if crate["status"] == "planned" else ""
            crates.append(f'<li class="crate{planned}">{name} {badge(crate["status"])}'
                          f'<span class="crate-summary">{esc(crate["line"])}</span></li>')
        cards.append(f'<article class="area"><h3 class="area-title"><span class="area-icon" aria-hidden="true">{esc(area["key"])}</span>'
                     f'{esc(area["name"])}</h3><ul class="crate-list">{"".join(crates)}</ul></article>')
    return f'<div class="areas">\n' + "\n".join(cards) + "\n</div>"


def sidebar(current):
    groups = []
    for area in AREAS:
        links = []
        for crate in area["crates"]:
            href = crate_href(crate)
            label = esc(crate["name"])
            if crate["status"] != "released":
                label += " " + badge(crate["status"])
            if href is None:
                links.append(f'<li><span class="side-plain">{label}</span></li>')
            else:
                mark = ' aria-current="page"' if crate["name"] == current else ""
                links.append(f'<li><a href="{href}"{mark}>{label}</a></li>')
        groups.append(f'<li class="side-group"><p class="side-area">{esc(area["name"])}</p><ul>{"".join(links)}</ul></li>')
    return f'<ul class="side-list">{"".join(groups)}</ul>'


def review_rows(crate, all_reviews):
    rows = []
    for r in all_reviews:
        verdict = r["verdicts"].get(crate)
        if not verdict:
            continue
        fixes = f' · <a href="{REPO}/blob/main/docs/rust-crates/reviews/{r["fixes"]}">fixes</a>' if r["fixes"] else ""
        rows.append(f'<tr><td><a href="{REPO}/blob/main/docs/rust-crates/reviews/{r["file"]}">Review {esc(r["id"])}: {esc(r["label"])}</a>{fixes}</td>'
                    f'<td>{esc(verdict)}</td></tr>')
    if not rows:
        return "<p>No review of this crate yet.</p>"
    return ('<div class="table-wrap"><table class="data"><thead><tr><th scope="col">Review</th><th scope="col">Verdict</th></tr></thead>'
            f'<tbody>{"".join(rows)}</tbody></table></div>')


def review_list(all_reviews):
    return "\n".join(f'<li><a href="{REPO}/blob/main/docs/rust-crates/reviews/{r["file"]}"><span class="rv-id">{esc(r["id"])}</span>'
                     f'{esc(r["label"])}</a></li>' for r in all_reviews)


def route_table(facts):
    rows = "".join(f"<tr><td><code>{esc(route)}</code> <span class=\"what\">{esc(what)}</span></td><td>{native}</td><td>{wasm}</td></tr>"
                   for route, what, native, wasm in facts["routes"])
    return ('<table class="data"><thead><tr><th scope="col">Time in the crates, per route</th><th scope="col">Native</th>'
            f'<th scope="col">Wasm on V8</th></tr></thead><tbody>{rows}</tbody></table>')


def install_block(name):
    line = f'{name} = {{ git = "{REPO}", tag = "{TAG}" }}'
    note = ""
    if unreleased(name):
        note = (f'<p class="note-line">The <code>main</code> branch has changes since {TAG} that are not tagged yet. '
                f'They are under "Unreleased" in the <a href="{REPO}/blob/main/crates/{name}/CHANGELOG.md">CHANGELOG</a>.</p>')
    return (f'<div class="command"><code>{esc(line)}</code>'
            f'<button type="button" class="copy" data-copy="{esc(line)}" hidden>Copy</button></div>{note}')


# --- Assembly ----------------------------------------------------------------------

def fill(text, values, where):
    def one(match):
        key = match.group(1)
        if key not in values:
            fail(f"{where}: unknown placeholder {{{{{key}}}}}")
        return values[key]
    return re.sub(r"\{\{([a-z0-9_:./ -]+)\}\}", one, text)


def page(meta, body, values, where):
    layout = read(SRC / "layout.html")
    values = dict(values, title=esc(meta["title"]), description=esc(meta["description"]),
                  body=fill(body, values, where), nav_get_started=meta.get("nav", ""))
    return fill(layout, values, "src/layout.html")


def split_meta(text, where):
    match = re.match(r"<!--\s*title:\s*(.+?)\n\s*description:\s*(.+?)\s*-->\n", text, re.S)
    if not match:
        fail(f"{where}: missing the <!-- title: … description: … --> header")
    return {"title": match.group(1).strip(), "description": match.group(2).strip()}, text[match.end():]


def check_catalogue():
    """The status of each crate must match the repository: a folder for released and
    in-progress crates, none for planned ones, and a crate page for each released one."""
    import subprocess
    tagged = subprocess.run(["git", "ls-tree", "--name-only", f"{TAG}:crates"], cwd=ROOT,
                            capture_output=True, text=True)
    in_tag = set(tagged.stdout.split()) if tagged.returncode == 0 else None
    if in_tag is None and os.environ.get("CI"):
        fail(f"the tag {TAG} is missing: check out with its tags (fetch-depth: 0)")
    for area in AREAS:
        for crate in area["crates"]:
            name, status, exists = crate["name"], crate["status"], (ROOT / "crates" / crate["name"]).is_dir()
            if status == "planned" and exists:
                fail(f"catalogue.py: {name} is 'planned' but crates/{name} exists")
            if status != "planned" and not exists:
                fail(f"catalogue.py: {name} is '{status}' but crates/{name} does not exist")
            if status == "released" and not (SRC / "crates" / f"{name}.html").is_file():
                fail(f"catalogue.py: {name} is released but src/crates/{name}.html is missing")
            if in_tag is not None and (status == "released") != (name in in_tag):
                fail(f"catalogue.py: {name} is '{status}', but its presence in the tag {TAG} says otherwise")


def build():
    check_catalogue()
    facts, all_reviews = starter_facts(), reviews()
    values = {
        "repo": REPO, "tag": TAG, "e2e": facts["e2e"], "review_count": str(len(all_reviews)),
        "areas": areas(), "review_list": review_list(all_reviews), "route_table": route_table(facts),
        "us_sign_in": next(w for r, _, _, w in facts["routes"] if r == "POST /sign-in"),
        "released_count": str(sum(c["status"] == "released" for a in AREAS for c in a["crates"])),
    }
    for name, (raw, gz) in facts["sizes"].items():
        values[f"wasm:{name}"] = f"{raw} raw, {gz} gzip"
    if DIST.exists():
        shutil.rmtree(DIST)
    shutil.copytree(STATIC, DIST)
    css = "\n".join(read(p) for p in sorted((SITE / "css").glob("*.css")))
    (DIST / "site.css").write_text(css, encoding="utf-8")

    for source, target in (("home.html", "index.html"), ("404.html", "404.html")):
        meta, body = split_meta(read(SRC / source), source)
        (DIST / target).write_text(page(meta, body, values, source), encoding="utf-8")

    pages = CRATE_PAGES
    for i, name in enumerate(pages):
        where = f"src/crates/{name}.html"
        meta, body = split_meta(read(SRC / "crates" / f"{name}.html"), where)
        nxt = pages[(i + 1) % len(pages)]
        local = dict(values, crate=name, sidebar=sidebar(name), install=install_block(name),
                     reviews=review_rows(name, all_reviews), next_href=f"/crates/{nxt}/", next_name=nxt)
        what, marker, rest = body.partition("<!-- install -->")
        if not marker:
            fail(f"{where}: missing the <!-- install --> marker between sections 1 and 3")
        docs = fill(read(SRC / "crate-page.html"),
                    dict(local, what=fill(what, local, where), use_it=fill(rest, local, where)), "src/crate-page.html")
        out = DIST / "crates" / name / "index.html"
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(page(meta, docs, local, where), encoding="utf-8")
    llms()
    print(f"build.py: wrote {DIST.relative_to(ROOT)} ({len(pages)} crate pages, {len(all_reviews)} reviews, e2e {facts['e2e']})")


# --- llms.txt ----------------------------------------------------------------------

def about(readme):
    """The `description` of the frontmatter of a README."""
    match = re.match(r"---\n.*?^description: (.+?)$.*?^---$", read(readme), re.S | re.M)
    if not match:
        fail(f"{readme.relative_to(ROOT)}: no description in the frontmatter")
    return match.group(1).strip().strip('"')


def llms():
    """The kit as plain text for an AI agent (llmstxt.org). Each crate has the description
    of its README and a link to that README in the release, as Markdown."""
    raw = f"{REPO.replace('github.com', 'raw.githubusercontent.com')}/{TAG}"
    crates = [c["name"] for a in AREAS for c in a["crates"] if c["status"] == "released"]
    lines = [
        "# mobayilo-backend-kit", "", f"> {about(ROOT / 'README.md')}", "",
        f"Release {TAG}, Apache-2.0. Add a crate by its tag, then follow the numbered steps in its README:", "",
        "```toml", "[dependencies]", f'{crates[0]} = {{ git = "{REPO}", tag = "{TAG}" }}', "```", "",
        "Each README has the sections \"Use it\" and \"Risks you accept\". Read both before you use the crate.", "",
        "## Crates", "",
        *(f"- [{name}]({raw}/crates/{name}/README.md): {about(ROOT / 'crates' / name / 'README.md')}" for name in crates), "",
        "## More", "",
        f"- [README of the kit]({raw}/README.md): the list of crates, and how to upgrade from an older release",
        f"- [Command line guide]({raw}/docs/rust-crates/cli-guide.md): the rules of cli-base and agent-cli",
        f"- [Example Worker for agents]({REPO}/tree/{TAG}/examples/agent-worker): REST, MCP and A2A with tokens, limits and a record",
        f"- [Example Worker for people]({REPO}/tree/{TAG}/examples/worker-starter): sign-in, forms and a newsletter",
        f"- [Security reviews]({REPO}/tree/{TAG}/docs/rust-crates/reviews): every independent review and its corrections",
    ]
    (DIST / "llms.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")


# --- Link check --------------------------------------------------------------------

def check_links():
    pages = sorted(DIST.rglob("*.html"))
    ids = {p: set(re.findall(r'\sid="([^"]+)"', read(p))) for p in pages}
    broken = []
    for p in pages:
        for ref in re.findall(r'(?:href|src)="([^"]+)"', read(p)):
            if re.match(r"^(https?:|mailto:)", ref):
                continue
            path, _, frag = ref.partition("#")
            if not path:
                target = p
            elif not path.startswith("/"):
                broken.append(f"{p.relative_to(DIST)}: relative link {ref}")
                continue
            else:
                target = DIST / path.lstrip("/")
                if path.endswith("/"):
                    target = target / "index.html"
                if not target.is_file():
                    broken.append(f"{p.relative_to(DIST)}: {ref} (no file)")
                    continue
            if frag and target.suffix == ".html" and frag not in ids.get(target, set()):
                broken.append(f"{p.relative_to(DIST)}: {ref} (no id #{frag})")
    if broken:
        fail("broken internal links:\n  " + "\n  ".join(broken))
    print(f"build.py: {len(pages)} pages, every internal link resolves")


if __name__ == "__main__":
    if "--check" not in sys.argv[1:]:
        build()
    check_links()
