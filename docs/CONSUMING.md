# Consuming the engine from another repository

This page is for a consumer outside this repository — the launcher
([GIOCHI-APP#10](https://github.com/xtrempkch-droid/GIOCHI-APP/issues/10)) is the first
one. Issue #23 asked for a **consumable artifact** and for three contract answers; both
are here, with the command that produced each number.

The engine is **not published to a registry**. Options A/B/C below are what exists; B is
the recommended one because it pins the bytes, not a branch.

## Option B — release source archive (recommended)

Every release attaches `giochi-engine-<version>-source.tar.gz` and its `SHA256SUMS`.
The archive contains a **standalone workspace** with only `giochi-engine` and
`giochi-engine-3d`, so a path dependency works outside this repository:

```bash
curl -LO https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D/releases/download/v0.5.9/giochi-engine-0.5.9-source.tar.gz
curl -LO https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D/releases/download/v0.5.9/SHA256SUMS
sha256sum -c SHA256SUMS
tar -xzf giochi-engine-0.5.9-source.tar.gz -C vendor/
```

```toml
# Cargo.toml of the consumer
[dependencies]
giochi-engine-3d = { path = "vendor/giochi-engine-0.5.9-source/giochi-engine-3d",
                     default-features = false, features = ["sdl2-system"] }
```

`default-features = false` is **not** an optimisation here: the default is
`sdl2-bundled`, which compiles SDL2 from source and is the wrong choice on a console
whose image already ships SDL2 (see "Supported feature combinations").

The archive ships no `Cargo.lock` on purpose: a library consumer resolves against its
own workspace. The script that builds the archive
(`scripts/package-engine-source.sh`) verifies it by extracting it to a temporary
directory and compiling `giochi-engine-3d` from there, once with bundled SDL2 and once
with `sdl2-system`. An archive that does not build is not published.

## Option C — git dependency pinned by tag

The workspace root is a virtual manifest, and cargo finds a member by package name, so
this works and is verified (`cargo check` against a tagged local repository):

```toml
[dependencies]
giochi-engine-3d = { git = "https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D",
                     tag = "v0.5.9",
                     default-features = false, features = ["sdl2-system"] }
```

Pin `tag` (or better, `rev`) and not `branch`: a branch is the `path = "../.."`
problem with a URL. A git dependency clones the repository once per consumer build and
needs network the first time; option B avoids both.

## Option A — registry

**Published since 2026-12-13.** `giochi-engine` and `giochi-engine-3d` are at 0.5.9:

```toml
[dependencies]
giochi-engine-3d = { version = "0.5.9", default-features = false, features = ["sdl2-system"] }
```

Verified with an external project that has no path or git dependency: `cargo run` from
the registry prints `giochi-engine-3d 0.5.6 from crates.io; cube = 24 vertices, 36
indices`. `giochi-net`, `giochi-engine-capi` and `giochi-engine-lua` are **not** published;
run `scripts/publish.sh --publish` (no `--minimal`) when they are wanted.

The rest of this section is the record of how the two names were confirmed, kept because
the 403 is still the thing people send as evidence.

`crates.io` says "not published" with **404**, not 403. The distinction matters
because the 403 was read as evidence and it is not: crates.io refuses any request whose
`User-Agent` is missing, for *every* crate. Measured on 2026-12-13:

```text
# exactly the command issue #23 quoted as proof
$ curl -s -o /dev/null -w '%{http_code}' https://crates.io/api/v1/crates/giochi-engine-3d
403
$ curl -s -o /dev/null -w '%{http_code}' https://crates.io/api/v1/crates/serde
403          # <- a crate that certainly exists answers the same, so 403 proves nothing
```

With a `User-Agent` the same two requests separate:

```text
$ UA='giochi-check (https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D)'
$ curl -s -o /dev/null -w '%{http_code}' -H "User-Agent: $UA" \
    https://crates.io/api/v1/crates/giochi-engine-3d
404          # the name is free / the crate is not there
$ curl -s -o /dev/null -w '%{http_code}' -H "User-Agent: $UA" \
    https://crates.io/api/v1/crates/serde
200          # the check works
```

`scripts/check-registry.sh` encodes that: it queries `serde` first as a **control** and
refuses to report anything about this workspace when the control is not `200`, because a
blocked endpoint must never be read as "not published". Current state, and it is
deliberate:

```text
$ scripts/check-registry.sh
    serde: 200
crate                  HTTP   result
giochi-engine          404    not published
giochi-engine-3d       404    not published
giochi-net             404    not published
giochi-engine-capi     404    not published
giochi-engine-lua      404    not published
```

The metadata is already registry-shaped: every crate has `description`, `license`,
`rust-version` and `repository`, and every path dependency carries a matching `version`,
which is what `cargo publish` requires. `cargo publish --dry-run -p giochi-engine` was
measured to pass on 2026-12-13 (packages 109 files, 1.1 MiB, verifies by compiling from
the archive), so the only missing piece is a crates.io token — publishing is a release
step, not a code change.

If a registry is wanted, the order is forced by the dependencies: `giochi-engine` first,
then `giochi-engine-3d` and `giochi-net`, then `giochi-engine-capi` and
`giochi-engine-lua`. Versions on crates.io are permanent (they can be yanked, never
removed), which is why B remains the recommended path: it pins bytes without reserving a
public name.

### Publishing — what only the owner can do, and what the repository does for you

`scripts/publish.sh --check` runs every check that does **not** need a token and reports
the state. Measured on 2026-12-13, with nothing published:

```text
$ scripts/publish.sh --check
==> giochi-engine
  ok       dry run passed
==> giochi-net
  ok       dry run passed
==> giochi-engine-3d
  blocked  no matching package named `giochi-engine` found is not on crates.io yet
==> giochi-engine-capi
  blocked  ...
==> giochi-engine-lua
  blocked  ...
```

Three things cannot be done from here, and none of them is a code change:

1. **the account.** crates.io authenticates through GitHub; the names can only be
   claimed by the account that will own them;
2. **the token.** Created at <https://crates.io/settings/tokens> with the `publish-new`
   and `publish-update` scopes, then stored locally with `cargo login` (it goes to
   `$CARGO_HOME/credentials.toml`, never into the repository and never into a workflow
   file — a token in a workflow is a token that can be exfiltrated by a pull request);
3. **the decision.** A published version can be yanked but never deleted, and the number
   can never be reused. That is why `--publish` refuses a dirty tree, refuses a HEAD
   that the `v<version>` tag does not point at, and refuses a version that is already on
   the registry — it publishes exactly a commit that exists.

With the token in place:

```bash
cargo login                          # paste the token from the settings page
scripts/publish.sh --publish --minimal   # the two crates a 3D consumer needs
scripts/publish.sh --publish             # all five, later, if wanted
```

The script publishes layer by layer and waits for each crate to appear in the index
before the next layer, because `cargo publish` resolves dependencies from the registry
and not from the workspace — the three `blocked` lines above are what that means in
practice. It then stops if a crate does not appear within five minutes instead of
continuing into a build that cannot succeed.

Minimum for the launcher ([GIOCHI-APP#10](https://github.com/xtrempkch-droid/GIOCHI-APP/issues/10)),
which needs `giochi-engine-3d`: **two crates**, `giochi-engine` and `giochi-engine-3d` —
that is what `--minimal` selects, and the set is closed because `giochi-engine-3d` has
exactly one path dependency. The other three are independent and can be published later at
the same version, or not at all.

`readme` is inherited from the workspace root, so every crate page shows the project
README instead of an empty page. `giochi-engine` and `giochi-engine-3d` declare
`[package.metadata.docs.rs] features = ["sdl2-bundled"]`, the only SDL2 combination that
can build on docs.rs — that is a deliberate choice to be confirmed on the first publish,
since docs.rs compiles SDL2 from source there.

## Supported feature combinations

| Target | Command | What it links |
|---|---|---|
| Desktop / CI (x86_64) | `cargo build` (default features) | `sdl2-bundled`: SDL2 core compiled from source; image/mixer/ttf from the system |
| Console image (aarch64, KMSDRM) | `--no-default-features --features sdl2-system` | the SDL2 already in the image, via `pkg-config` |

`sdl2-bundled` and `sdl2-system` must never be enabled together: cargo unions features,
`sdl2-sys` gives `bundled` priority, and the build silently runs CMake — which is what
`scripts/check-features.sh` guards. For a cross build the `pkg-config` variables are
mandatory; the full recipe with the reason for each is in
[CROSS_COMPILE.md](CROSS_COMPILE.md#linking-the-sdl2-already-in-the-image-sdl2-system):

```bash
PKG_CONFIG_ALLOW_CROSS=1 \
PKG_CONFIG_LIBDIR=/usr/lib/aarch64-linux-gnu/pkgconfig:/usr/share/pkgconfig \
    scripts/build-aarch64.sh --release --no-default-features --features sdl2-system
```

On a desktop with a system SDL2, `CMAKE_POLICY_VERSION_MINIMUM=3.5` is only needed for
the bundled build (SDL2's CMake project still declares a 3.0 policy floor that CMake 4
rejects). A `.cargo/config.toml` inside a vendored dependency is not read by the
consumer's cargo, so a consumer that uses `sdl2-bundled` sets that variable itself.

## Contract answers (issue #23, "o que o app precisa que a engine garanta")

### 1. `RenderContext3D` does not need the 2D `RenderContext`

True, and structural (ADR-037). `RenderContext3D::new` takes a `GlContext`, which is
created from an SDL `Window`; nothing in the 3D path touches `sdl2::render` or the 2D
renderer. A 3D scene plus a 2D HUD is the intended combination, not a workaround:
`giochi-engine-3d` owns the GL context and the HUD draws through
`giochi-engine-3d::ui` ([UI.md](UI.md)).

Proof in the repository: `giochi-engine-3d/tests/context_smoke.rs` and every 3D example
(`cube_demo`, `mini_fps`, `gltf_viewer`, `ball_balance`) build a `Platform`, a `Window`
and a `RenderContext3D` and never create a 2D engine.

### 2. `set_render_scale` is not a no-op on the 640×480 panel — measured

R35S (RK3326 / Mali-G31, panel 640×480, Buildroot, release build), 2026-12-02.
`mini_fps --frames 600 --auto --bench`, `render_ms` is the draw time around
`glFinish`, excluding presentation (the swap blocks at 60 Hz and would hide the
saving). Three runs per row:

| `--scale` | Scene size | `render_ms` | Δ vs 1.00 |
|---|---|---:|---:|
| 1.00 | 640×480 | 5.78 | — |
| 0.75 | 480×360 | 4.63 | −20 % |
| 0.50 | 320×240 | 3.70 | −36 % |

The frame stays at 59.8–60.0 fps in every arm because 5.78 ms is well inside the
16.7 ms budget at 60 Hz — the scale saves time, it does not change the frame rate while
there is headroom. If the app's scene is heavier, the saving is what buys the headroom;
the knob does what it says. A `--overdraw` probe was added to `mini_fps` for the
fill-bound case; on this panel even eight floor passes stayed under the cap.

The captured frame is still the panel's size: `read_pixels` runs the upscale pass before
reading, and `tests/upscale.rs` asserts the presented image is 640×480 while the scene
renders at 480×360.

### 3. What is deliberately not in the source archive

- The C ABI (`giochi-engine-capi`, `giochi.h`, `libgiochi.so`/`.a`). A C consumer uses
  the binary releases instead; the header and the library are there, per target.
- The editor and the racer: they are consumers of the engine, not part of it.
- A `Cargo.lock`: a library consumer resolves its own.

## Verifying an artifact

```bash
sha256sum -c SHA256SUMS                       # bytes match the release
tar -tzf giochi-engine-0.5.9-source.tar.gz | head
# and, before trusting it in a product build:
cargo check -p giochi-engine-3d --no-default-features --features sdl2-system
```

`scripts/package-engine-source.sh` is the script that produced the archive, and the
release workflow runs it on every tag before uploading.
