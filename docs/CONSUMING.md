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
curl -LO https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D/releases/download/v0.5.4/giochi-engine-0.5.4-source.tar.gz
curl -LO https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D/releases/download/v0.5.4/SHA256SUMS
sha256sum -c SHA256SUMS
tar -xzf giochi-engine-0.5.4-source.tar.gz -C vendor/
```

```toml
# Cargo.toml of the consumer
[dependencies]
giochi-engine-3d = { path = "vendor/giochi-engine-0.5.4-source/giochi-engine-3d",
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
                     tag = "v0.5.4",
                     default-features = false, features = ["sdl2-system"] }
```

Pin `tag` (or better, `rev`) and not `branch`: a branch is the `path = "../.."`
problem with a URL. A git dependency clones the repository once per consumer build and
needs network the first time; option B avoids both.

## Option A — registry

Not offered. `cargo publish` needs a registry account and a token, and the workspace's
package metadata (`repository`) would have to point at this repository first. If the
launcher needs a registry, say so and the publish becomes a release step; until then,
B and C are the supported paths.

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
tar -tzf giochi-engine-0.5.4-source.tar.gz | head
# and, before trusting it in a product build:
cargo check -p giochi-engine-3d --no-default-features --features sdl2-system
```

`scripts/package-engine-source.sh` is the script that produced the archive, and the
release workflow runs it on every tag before uploading.
