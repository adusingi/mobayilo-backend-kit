---
type: Readme
title: "The site of mobayilo-backend-kit"
description: How to build, preview, check and deploy the static site of the kit at kit.mobayilo.com.
tags: [site, static, cloudflare-workers]
---

# The site of mobayilo-backend-kit

Maintained by adusingi. AI tools wrote much of the code.

A static site: the home page, one page for each released crate, and a 404 page. It
has no external requests (fonts, styles and script are served from the site) and it
works without JavaScript. The script only adds the Copy buttons, the pager of the
code deck, the filter of the crate menu and the "On this page" marker.

## Build

```sh
python3 site/build.py          # build site/dist/, then check every internal link
python3 site/build.py --check  # check the links of an existing site/dist/ only
```

The build needs Python 3 (standard library only) and git. It fails when a fact is
missing or a link is broken. It reads its facts from the repository, so a number on
the site has one source:

| Fact | Source |
| --- | --- |
| The e2e count, the route timings, the Wasm sizes | `examples/worker-starter/README.md` |
| The review list and the verdicts | `docs/rust-crates/reviews/*.md` |
| "On `main`, not tagged yet" | `## Unreleased` in the CHANGELOG of each crate |
| `llms.txt`, the kit as text for an AI agent | The `description` of each README |
| Areas, crates and their status | `site/catalogue.py`, checked against `crates/` and the tag |

## Files

- `build.py`: the build and the link check.
- `catalogue.py`: the areas and the crates, with their status.
- `src/layout.html`: the frame of every page. `src/home.html`, `src/404.html`, and
  `src/crate-page.html` with one fragment per crate in `src/crates/`.
- `css/`: one file per concern, joined in name order into `dist/site.css`.
- `static/`: copied as it is: the script, the favicon, `robots.txt`, `_headers` and
  the fonts (DM Sans and Inconsolata, with their OFL licence texts).

A new released crate: add it to `catalogue.py` with the status `released` and write
`src/crates/<name>.html` with the four sections `what`, `use`, `measure` and `risks`
(the build adds Install and Security reviews).

## Preview

```sh
python3 -m http.server 4180 --directory site/dist
```

This server does not use `404.html` and does not send the headers of `_headers`;
Cloudflare does both.

## Deploy

The site is a Cloudflare Worker with static assets only (`wrangler.jsonc`), at the
custom domain `kit.mobayilo.com`. From `site/`:

```sh
npm ci
python3 build.py
npx wrangler deploy
```

`npx wrangler deploy --dry-run` checks the configuration without a login. CI runs
the build, the link check and the dry run (job `site`).
