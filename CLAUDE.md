# svg2gcode (HaikuZen fork)

This repo is a fork of [sameer/svg2gcode](https://github.com/sameer/svg2gcode). The fork adds features for pen plotting, especially of SVGs traced from images, and offers suitable parts back upstream.

## Remotes and branches

| Remote | Repo | Purpose |
|---|---|---|
| `origin` | HaikuZen/svg2gcode | The fork. Pushing to `main` deploys the web app (`web-deploy.yml`). |
| `upstream` | sameer/svg2gcode | Base for upstream PR branches. Keep this remote. |

- **Fork `main`:** gets features through PRs on the fork (merged: #1, #2, #3, and the syncs with sameer #4 and #5).
- **Upstream PR branches:** start each one from `upstream/main`, never from fork `main`. Fork `main` contains fork-only features and this file.
- **Sync with sameer** by merging `upstream/main` into a branch from fork `main`. Run the checks, then open a PR into fork `main`. Don't rebase fork `main`. Last synced 2026-12-29, at `5dfa43e`. sameer squash-merges, so changes from this fork (such as #174) come back as different commits and conflict with the fork's originals: take the fork's side when it is a superset.
- **Keep a branch until its upstream PR is merged or closed.** sameer squash-merges, so git won't recognise a merged branch as merged. Before deleting one, compare its files with `upstream/main`.

## Upstream PRs to sameer

| PR | Branch | Status |
|---|---|---|
| [#165](https://github.com/sameer/svg2gcode/pull/165) CI: fall back to an earlier nightly | `ci-nightly-fallback` (deleted) | Merged 2026-12-11 |
| [#166](https://github.com/sameer/svg2gcode/pull/166) Fit to area and bed-size check | `fit-to-area-and-bed-check` | Open since 2026-11-29, no review yet. Rebased onto `5dfa43e` on 2026-12-29. |
| [#167](https://github.com/sameer/svg2gcode/pull/167) Traced-image cleanup | `traced-image-cleanup` (deleted) | Closed 2026-12-13 after review. The selector part moved to #174. |
| [#174](https://github.com/sameer/svg2gcode/pull/174) Selector filter field and help in the web settings | `selector-filter-web` | Merged 2026-12-13 ("Looks good, thanks!"). |

When an upstream PR changes state, update this table.

### Not offered upstream yet
- **Colour layers** (fork #2, #3): split output by colour, pen palette, skip colours, per-colour previews. For traced images they depend on "fill as outline", which sameer declined, so offering them upstream would need a redesign.

## sameer's stated direction (review of #167, 2026-12-12)

Check new upstream proposals against these first:
- **svg2gcode should translate the SVG faithfully.** Preprocessing that changes geometry, such as simplify, doesn't belong in the library. It would fit an svg2svg tool, which doesn't exist yet.
- **Fills need a proper design for different machine types** (laser, CNC and so on); see [issue #15](https://github.com/sameer/svg2gcode/issues/15). Tracing a fill's outline is "technically wrong". Users can add a stroke in the SVG instead.
- **Use the SVG itself to drop shapes**, for example `display:none`, instead of filters such as minimum shape size.
- **Small, separate PRs are welcome** for UI improvements and fixes, such as the selector filter field.

**Fork-only features:** fill as outline, minimum shape size, simplify, and colour layers stay in the fork (`main`).

## Checks before pushing

CI (`workspace.yml`) runs lint with a nightly toolchain, because `rustfmt.toml` uses nightly-only options. To check locally:

```bash
cargo +nightly fmt --all --check
# clippy with -D warnings for each feature combination of svg2star and svg2gcode (none, serde, image, serde+image), plus svg2gcode-cli, svg2gcode-web and svg2epilog
cargo +nightly clippy -p svg2star --no-default-features --tests -- -D warnings
cargo +nightly clippy -p svg2gcode-web --tests -- -D warnings
cargo test --workspace
cargo build -p svg2gcode-web --target wasm32-unknown-unknown
```

sameer's workspace `Cargo.toml` denies `clippy::indexing_slicing` (including in tests): use `get`, `first`, iterators or slice patterns instead of `[i]`.

The `epilog` crate (package `svg2epilog`, Epilog laser backend) builds `ConversionConfig` literals in its tests; new settings need `..Default::default()` there.

Geometry is in-tree since sameer's #175 (December 2026): `svg2star::geom` replaces `lyon_geom` and `euclid`. `Box2D` and `Point` take no `<f64>`, `Transform2D` is `Transform`, `Box2D::from_points(first, rest)`, unions use `Box2D::union`, and curves flatten through the `Flatten` / `FlattenWithArcs` traits. sameer is still refining it (#187), so expect conflicts in `star/src/geom` users on the next sync.

`trunk` and the Spectre submodule aren't installed locally, so the full web bundle is only built in CI.

## Conventions
- **`poster-vintage.svg`:** the untracked test image in the repo root, a traced poster with 24 colours. Never commit it.
- **`gh` default repo:** set locally to the fork (`gh repo set-default HaikuZen/svg2gcode`). Still pass `-R HaikuZen/svg2gcode` or `-R sameer/svg2gcode` explicitly: PR numbers overlap between the two repos.
- **Commits and pushes:** only when asked. Use `--force-with-lease` when updating PR branches.
- **Raw strings in tests:** SVG test strings containing `"#` (such as `stroke="#fff"`) need `r##"…"##`.
