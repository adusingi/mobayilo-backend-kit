<!-- ikarita:start 0.1.0-alpha.16 -->
## The map of this repository (ikarita)

`docs/ikarita/` is the map of the architecture of this repository. The tool
ikarita writes it from the code at each commit.

Before you change code:

1. Read `docs/ikarita/README.md`. Then read the page of each part that you
   will change, and its "Used by": these parts can break.
2. When a file that you change has no description ("No description
   in the code."), write its description at the top of the file, in the
   template of `ikarita.toml`, in the same change. In a .vue, .svelte or
   .astro file, write it at the top of the first script block (Astro: the
   --- block). In a Ruby file, write it as # lines directly above the
   class or module of the file. The first sentence says what the part
   does for the app.
   The skill `ikarita` gives the rule of each language.
3. Never edit `docs/ikarita/` by hand.

Each commit prints the changed parts with no description, and
`ikarita check` in CI fails on them. ikarita writes this block and keeps it
current: do not edit it.
<!-- ikarita:end -->
