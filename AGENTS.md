<!-- ikarita:start 0.1.0-alpha.67 -->
## The map of this repository (ikarita)

`docs/ikarita/` is the map of the architecture of this repository. The tool
ikarita writes it from the code at each commit.

Before you change code:

1. Read `docs/ikarita/README.md`. Then read the page of each part that you
   will change, and its "Used by": these parts can break.
2. When a part that you change has no description, or its description no
   longer says what it does, run
   `ikarita describe <path> "<what it does>" --by <your tool/model>`
   in the same change. The first sentence says what the part does for the
   app. Never add description comments to code files.
3. Never edit `docs/ikarita/` by hand.
4. In the body of each commit, say what was wrong or missing for the user,
   in plain words, not what the code does. Never invent this reason. Keep
   the style of the repository for the subject.

Each commit prints the changed parts with no description. ikarita writes
this block and keeps it current: do not edit it.
<!-- ikarita:end -->
