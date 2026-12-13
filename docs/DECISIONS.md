# Architecture decisions — GIOCHI-ENGINE

Decisions are append-only. A decision is superseded, never silently rewritten:
add a new ADR that states what it replaces.

| ADR | Title | Status |
|---|---|---|
| 001 | Four-crate workspace | Accepted |
| 002 | Resources are opaque `u64` handles | Accepted |
| 003 | `thiserror` inside, `i32` + message outside | Accepted |
| 004 | Lua is the reference binding (not Python) | Accepted |
| 005 | 2D-only scope | Accepted |
| 006 | Every public struct is `#[repr(C)]` with `_reserved` | Accepted |
| 007 | Window title as a fixed `[u8; 64]` buffer | Accepted |
| 008 | Texture registry owns the SDL texture creator | Accepted |
| 009 | `KeyCode` is the SDL keycode as `u32` | Accepted |
| 010 | The engine is single-threaded | Accepted |
| 011 | `src/error.rs` added to the module tree | Accepted |
| 012 | ABI v1 is singleton-based (no context pointers) | Accepted |
| 013 | Wrapper structs keep a `_reserved` tail | Accepted |
| 014 | CMake 4 policy workaround for bundled SDL2 | Accepted |
| 015 | KMSDRM is auto-selected, with a loud desktop fallback | Accepted |
| 016 | `Platform` owns an `Rc`'d SDL context | Accepted |
| 017 | `sdl2` is built with `unsafe_textures` | Accepted |
| 018 | `RenderContext` owns the window and the texture registry | Accepted |
| 019 | Input snapshots per frame, with injectable state | Accepted |
| 020 | Gamepad axes and buttons are queried live from SDL | Accepted |
| 021 | Missing audio device degrades to silent mode | Accepted |
| 022 | The resource cache is keyed by the exact path string | Accepted |
| 023 | `Chunk`/`Music` are stored behind `Rc` in the handle registry | Accepted |
| 024 | The engine lends its subsystems to scenes; scenes never own them | Accepted |
| 025 | Scene transitions are requests applied after the frame | Accepted |
| 026 | `Engine::run_current` is the single loop; `--frames` lives in the engine | Accepted |
| 027 | The ARM64 gate is `cargo check`; linking is a separate, verified path | Accepted |
| 028 | A callback may use exactly what the engine lends it | Accepted |
| 029 | `Engine::step` shares the loop body with `run_current` | Accepted |
| 030 | Lua gets capabilities, not a global engine | Accepted |
| 031 | `Texture` freed by `Drop`, `Sound`/`Music` by the app | Accepted |
| 032 | The C-shaped rules are checked by a test, not by review | Accepted |
| 033 | The MSRV is verified, and it is not the one the prompt suggested | Accepted |
| 034 | Optional image decoders are probed, never assumed | Accepted |
| 035 | The drawable size is authoritative, not the configured size | Accepted |
| 036 | Assets ship as PNG plus a BMP twin, resolved at load time | Accepted |
| 037 | 3D is a separate crate, not a render backend | Accepted (supersedes ADR-005) |
| 038 | GLES 2.0 by default, 3.0 opt-in | Accepted |
| 039 | 3D uses an opaque engine pointer, unlike the 2D ABI v1 | Accepted |
| 080 | The ADR-034 image probe is removed by a decode test, at a dated review | Accepted |

---

## ADR-001 — Four-crate workspace

**Context.** The engine must be consumable from Rust *and* from any C-capable
language, and it must ship a reference scripting binding plus a demo.

**Decision.** Four crates:

| Crate | Kind | Responsibility |
|---|---|---|
| `giochi-engine` | lib | Idiomatic Rust API, C-shaped data. `#![forbid(unsafe_code)]`. |
| `giochi-engine-capi` | `rlib` + `cdylib` + `staticlib` | `#[no_mangle] extern "C"` surface, panics caught, `giochi.h`. |
| `giochi-engine-lua` | lib | Reference binding (phase 8). |
| `giochi-demo` | bin | Bootstrap, examples and the `lua` subcommand. |

**Why.** The `unsafe`, FFI and `mlua` dependencies stay out of the core crate, so
gameplay code cannot accidentally depend on them. The demo binary is the only
place that knows how to assemble a runnable app.

**Consequences.** The core cannot re-export anything unsafe. Every ABI addition is
a two-crate edit (engine + capi), which is intentional friction.

---

## ADR-002 — Resources are opaque `u64` handles

**Context.** `Rc<Texture>`/`Arc<Texture>` cannot cross a language boundary, and
ownership would become ambiguous.

**Decision.** Users only ever see `u64` (`TextureHandle`, `SoundHandle`,
`MusicHandle`, `SceneHandle`), with `0` meaning null. The `Rc<T>` lives inside a
crate-private `HandleRegistry<T>` (`RefCell<HashMap<u64, Rc<T>>>` + atomic
counter). Handles are never reused.

**Consequences.**
* Lifetime is explicit: create/destroy pairs, no RAII at the boundary.
* A stale handle can never alias a new resource.
* Destroying an unknown handle is a reported error.
* The engine is therefore not stateless: no resource can outlive the engine.

---

## ADR-003 — `thiserror` inside, `i32` + message outside

**Context.** Rust callers want typed errors with `?`; C callers cannot see Rust
enums or `Box<dyn Error>`.

**Decision.** Rust API returns `GiochiResult<T> = Result<T, GiochiError>`, where
`GiochiError` is a `thiserror` enum. The C ABI returns `int32_t` codes from
`giochi_engine::error::codes` plus a thread-local message retrieved with
`giochi_get_last_error()`.

**Consequences.** Every error variant must map to a code (`GiochiError::code()`),
so the code table is the single place where the two worlds meet. `GiochiError`
never crosses FFI.

---

## ADR-004 — Lua is the reference binding (not Python)

**Decision.** `giochi-engine-lua` (mLua 0.10, vendored Lua 5.4) is the reference
binding. Python is used only as a *consumer* smoke test (`ctypes`) in phase 7.

**Why Lua.**
* Embeds as ~250 KB of C that cross-compiles cleanly to `aarch64` (vendored
  feature builds on ARM64 consoles).
* No GIL, no global runtime, no per-target CPython packaging.
* `mlua` gives safe wrappers and a mature `UserData` story for the engine handles.

**Why not Python as the binding.** CPython would have to be cross-compiled and
shipped for the console target, adds a large runtime and a GIL, and would drag
build-system requirements into the engine workspace. As a *test* it is ideal: it
proves the C ABI works from a completely different language with no Rust
involvement.

**Consequences.** Any C ABI change must be exercised from Lua in phase 8; the
Python test covers only version + basic lifecycle.

---

## ADR-005 — 2D-only scope

**Decision.** No 3D in v2. No render-backend abstraction, no mesh/vertex
buffer/shader/pipeline concepts, and no preparation for them.

**Why.** The 2D renderer is SDL2's `render` API, which is simple, well-tested on
KMSDRM and sufficient for the target games. 3D would require EGL + GLES, a
different resource model and a different pipeline design; designing for it now
would slow 2D and freeze the wrong abstractions.

**Consequences.** A future `giochi-engine-3d` crate (EGL + GLES) is the only
sanctioned path. It must not reuse `sdl2::render`.

**Superseded by ADR-037** for the 3D half: extension v2.1 adds phases 9–14, which build
that crate. The 2D decisions in this ADR stand unchanged — 3D is still a separate crate
with its own pipeline, and `giochi-engine` still does not grow 3D concepts.

---

## ADR-006 — Every public struct is `#[repr(C)]` with `_reserved`

**Decision.** Every `pub struct` is `#[repr(C)]`, has only primitive/public-safe
fields or private internals, and ends with `_reserved: [u32; N]`, `N >= 4`.
Public functions take no explicit lifetime and no generic parameters.

**Why.** It makes the C projection mechanical and guarantees that adding fields
cannot silently break layout for existing consumers.

**Consequences.** Data the user sees is plain values (`Vec2`, `Rect`, `Color`,
`Sprite`, `Camera`, `Time`, `EngineConfig`). Rich behaviour lives in methods, not
in fields. `tests/abi_layout.rs` asserts the resulting sizes.

---

## ADR-007 — Window title as a fixed `[u8; 64]` buffer

**Context.** `EngineConfig` must be C-shaped; `String` is forbidden.

**Options.** `*const c_char` (needs `unsafe`, lifetime rules, NULL handling) or a
fixed inline buffer.

**Decision.** `title: [u8; 64]`, NUL-terminated UTF-8, truncated on a character
boundary. Rust callers use `EngineConfig::new(width, height, title)`; C callers
write into `config.title`.

**Consequences.** Titles longer than 63 bytes are truncated. A C caller that
writes invalid UTF-8 gets `title_str() == ""` instead of undefined behaviour.

---

## ADR-008 — Texture registry owns the SDL texture creator

**Context.** The prompt sketches `create_texture(creator, path)`. A creator
parameter would force a generic (`TextureCreator<T>`) or a lifetime-bearing
public signature, both forbidden by ADR-006.

**Decision.** `TextureRegistry` stores the creator internally; the public API is
`TextureRegistry::create_texture(&self, path: &str) -> GiochiResult<TextureHandle>`.

**Consequences.** The registry must be constructed after (and tied to) the render
context. That is already the engine's lifecycle: renderer first, then textures.

---

## ADR-009 — `KeyCode` is the SDL keycode as `u32`

**Context.** A Rust `enum` for keys would need a C layout contract and would have
to mirror SDL's ~200 keycodes.

**Decision.** `pub type KeyCode = u32`, holding the SDL keycode value (`SDLK_*`).
The engine's constants (`KEY_W`, `KEY_ESCAPE`, ...) are provided for the common
keys; any other SDL keycode can be passed numerically.

**Consequences.** No enum-layout negotiation with other languages, no exhaustive
matching, and new keys need no engine release. The trade-off is that invalid
keycodes are simply "never down" instead of a type error.

---

## ADR-010 — The engine is single-threaded

**Decision.** All engine objects live on one thread. Registries use `Rc` and
`RefCell`; public objects are intentionally neither `Send` nor `Sync`.

**Why.** SDL2 rendering, windowing and mixer are single-threaded on KMSDRM, and
the target consoles have no use for engine-level threading. `Arc<Mutex<...>>`
would add atomics and lock noise to every draw call for zero benefit.

**Consequences.** A consumer that wants threads must marshal work onto the engine
thread; the C ABI documents this. `Handle` values themselves are plain `u64` and
may be stored anywhere.

---

## ADR-011 — `src/error.rs` added to the module tree

**Context.** The project structure lists one file per subsystem but no home for
the error type, while golden rule 3 requires `thiserror`-based errors.

**Decision.** Add `giochi-engine/src/error.rs`, re-exported as
`giochi_engine::GiochiError`, `GiochiResult` and `codes`.

**Why.** Errors are a cross-cutting concern: putting them under `core` would make
`math` and `render` depend on `core`, violating the layering rules.

**Consequences.** One extra file; no module dependency violations.

---

## ADR-012 — ABI v1 is singleton-based (no context pointers)

**Context.** The prompt's illustrative header passes `GiochiRenderContext*` to
`sprite_draw`. Exposing a context pointer means exposing an engine-internal object
and adding a handle type the contract would have to define.

**Decision.** ABI v1 has one engine instance per process. Rendering, audio and
input are reached through free `giochi_render_*`, `giochi_audio_*` and
`giochi_input_*` functions; textures, sounds, music and scenes are handles.

**Why.** Fewer moving parts for C consumers, no opaque-pointer lifetime rules, no
possibility of drawing with a stale context. The Rust facade keeps the explicit
`RenderContext` object, which is where the type safety is useful.

**Consequences.** Multiple simultaneous windows/contexts are not expressible in
ABI v1. That is acceptable: the target console has one screen. If ever needed,
new `giochi_context_*` functions can be added without breaking existing code.

---

## ADR-013 — Wrapper structs keep a `_reserved` tail

**Context.** ADR-006 says *every* public struct carries reserved space, but some
public structs are wrappers with private internals (`Engine`, `Window`,
`RenderContext`, `Input`, `AudioSystem`, `SceneManager`, registries).

**Decision.** Apply `#[repr(C)]` and a private `_reserved: [u32; 4]` tail to those
wrappers as well. They are nevertheless never passed by value across FFI: the C
side sees handles and free functions.

**Why.** It keeps the rule absolute ("every public struct"), so a reviewer never
has to decide case by case, and it leaves room for future state without changing
the type's layout.

**Consequences.** A few unused words per object. No behavioural cost.

---

## ADR-014 — CMake 4 policy workaround for bundled SDL2

**Context.** `sdl2-sys 0.38` builds its vendored SDL2 with a CMake project that
declares `cmake_minimum_required(VERSION 3.0.x)`. CMake 4.x refuses to configure
such projects.

**Decision.** `.cargo/config.toml` sets
`CMAKE_POLICY_VERSION_MINIMUM = "3.5"` for every cargo invocation
(`force = false`, so a user value wins).

**Why.** It is the documented CMake 4 migration path, it changes no SDL2 source,
and it keeps `cargo build` a one-command operation on modern distros.

**Consequences.** If SDL2 is ever built outside cargo (e.g. a distro package), the
variable is harmless. Revisit when `sdl2-sys` bumps its CMake minimum.

---

## ADR-015 — KMSDRM is auto-selected, with a loud desktop fallback

**Context.** The production target boots straight into the engine and must use
SDL2's `kmsdrm` backend, but developers work on desktops where a compositor holds
DRM master and KMSDRM cannot start. Unconditionally defaulting to KMSDRM makes
`cargo run` fail on every development machine; never defaulting to it means the
console build quietly runs on the wrong driver.

**Decision.** Negotiation happens once, in `Platform::new`:

1. `SDL_VIDEODRIVER` already set → use it, never touch it
   (`VideoDriverChoice::Explicit`).
2. Not set → select `kmsdrm` (`VideoDriverChoice::AutoKmsdrm`).
3. Auto-selected `kmsdrm` fails to initialise → log a warning, unset the variable
   and retry with SDL's default desktop driver
   (`VideoDriverChoice::AutoFallback`).
4. An *explicit* driver that fails is never retried. The error names the driver,
   SDL's message, the DRM devices present and the relevant hints, and points at
   `SDL_VIDEODRIVER`.

**Why the fallback is not "silent".** It only ever happens when the engine, not
the user, chose the driver, it is logged at `warn`, and the resolved choice is
observable through `Platform::video_driver_choice()`. A console build that must
fail hard can check that value or set `SDL_VIDEODRIVER` explicitly.

**Consequences.** `cargo run -p giochi-demo` works on a desktop and still prefers
KMSDRM on a console. Consumers that switch on the choice can tell the two apart.

---

## ADR-016 — `Platform` owns an `Rc`'d SDL context

**Context.** SDL2 requires `SDL_Quit` to run after every window is destroyed, and
the `sdl2` crate ties subsystem lifetimes to the `Sdl` handle. A `Window` that only
borrowed the platform would force a lifetime parameter — forbidden on public
functions and structs.

**Decision.** `Platform` owns `Rc<SdlContext>` (the `Sdl`, video, timer and event
subsystems). `Window` holds a clone of that `Rc`, so a window may outlive the
`Platform` handle that created it. The field is private; no `Rc` is observable from
the public API.

**Why not a lifetime parameter.** `Window<'a>` would violate ADR-006 and would
infect every user signature. Why not `Arc`: the engine is single-threaded
(ADR-010), so atomics would be pure overhead.

**Consequences.** Field declaration order matters in `Window`: the SDL window drops
before the `Rc` releases the video subsystem. That ordering is documented on the
struct and is the reason the field is named `_context` and declared last.

---

## ADR-017 — `sdl2` is built with `unsafe_textures`

**Context.** Without that feature, `sdl2::render::Texture<'r>` borrows the canvas
and `TextureCreator::create_texture`/`create_texture_from_surface` do not exist at
all — only `Canvas::create_texture`, which returns a texture tied to the canvas
borrow. Storing textures in a `HashMap<u64, Rc<Texture>>` (ADR-002) is then
impossible without either a lifetime parameter on `TextureRegistry` (forbidden by
ADR-006) or `unsafe` raw-pointer juggling (forbidden in the core crate).

**Decision.** Enable the `unsafe_textures` cargo feature of `sdl2`. It changes
`Texture` to an owned value with a `Drop` impl that calls `SDL_DestroyTexture`, so
a texture can live in the handle registry independently of any borrow.

**Why this is sound in this engine.** The feature's documented hazard is using a
texture with a *different* canvas than its creator. The engine has exactly one
canvas for its whole lifetime (`RenderContext`) and one registry bound to that
canvas's creator (ADR-018), which is the same guarantee the feature asks for.

**Consequences.** One extra cargo feature, recorded in the workspace manifest with
a comment. If the engine ever needs multiple canvases, `TextureRegistry` must track
which renderer a texture belongs to.

---

## ADR-018 — `RenderContext` owns the window and the texture registry

**Context.** SDL binds a renderer to a window: `CanvasBuilder` consumes the
`sdl2::video::Window`. A `RenderContext` that only borrowed a `Window` would need a
lifetime parameter on a public struct and on `RenderContext::new`, both forbidden.

**Decision.** `Window::into_render_context()` consumes the `Window` (it splits into
the SDL window plus the shared SDL context), and `RenderContext` owns the canvas,
the `TextureRegistry` and the current `Camera`. Window-level operations the engine
still needs (`size`, `drawable_size`, `set_title`, `fit_camera_to_window`) are
delegated through the canvas.

**Consequences.**
* The lifecycle is explicit: create the `Window`, then hand it to the renderer.
* There is exactly one canvas and one registry per engine, which is also what makes
  ADR-017 sound and what the singleton C ABI (ADR-012) assumes.
* `RenderContext::textures()` borrows `&self`, so a draw loop must use the
  delegating methods (`create_texture`, `destroy_texture`, `texture_size`) instead
  of holding the registry reference across `clear`/`draw_*`/`present`. This is
  documented on `textures()`.

---

## ADR-019 — Input snapshots per frame, with injectable state

**Context.** Scenes need one consistent input view per frame, and the same input
code must be testable without a window and drivable from the C ABI and from
scripted replays. Two designs compete: query SDL directly from gameplay code, or
snapshot into an engine-owned state.

**Decision.** [`Input`] owns a snapshot. `Input::update(&[Event])` runs once per
frame, before the scene's `update`, and:

1. **clears** the one-frame data (pressed/released edges, mouse delta, wheel);
2. **applies** every event in order;
3. opens the first available controller if none is open.

Held state (keys down, buttons down, cursor position) survives the frame. Every
state machine is a pure method on its type (`KeyboardState::press/release`,
`MouseState::press/release/add_wheel`, `set_position`, `add_delta`), so tests and
replays drive the identical code path with no SDL involvement.

**Why not query SDL on demand.** It would fetch a different value on every call
inside one frame (SDL updates between calls), make edge detection impossible
without hidden globals, and force every query in the C ABI to touch SDL.

**Consequences.** One unavoidable extra step per frame (`input.update(&events)`),
documented in every example. Consumers that inject input use
`Input::without_gamepad()` plus `keyboard_mut()`/`mouse_mut()`.

---

## ADR-020 — Gamepad axes and buttons are queried live from SDL

**Context.** SDL can either deliver `ControllerAxisMotion`/`ControllerButtonDown`
events that the engine accumulates, or report the current device state on demand
(`GameController::axis`/`button`).

**Decision.** Query live. `GamepadState` holds the open `GameController` and
delegates `axis`/`is_down` to SDL, which already applies the dead zones and
curves from the controller mapping. The engine only handles
`ControllerDeviceAdded`/`ControllerDeviceRemoved`, because those change *which*
device is open.

**Why.** The live query is the authoritative current state, needs no accumulation
books, and cannot desynchronise if an event is dropped. It also keeps
`GamepadState` tiny: no axis array, no button set.

**Consequences.** Gamepad state cannot be injected the way keyboard and mouse can
(there is no virtual controller). Tests therefore cover id mapping and
normalisation directly and assert "disconnected ⇒ neutral" rather than faking a
device; a real controller is needed to exercise the live path.

---

## ADR-021 — Missing audio device degrades to silent mode

**Context.** `SDL_mixer` needs an open audio device to load and play anything.
CI containers, headless builders and consoles that have not started their sound
driver all lack one. Two options: fail `AudioSystem::new`, or start anyway.

**Decision.** `AudioSystem::new` only fails if the platform layer itself cannot be
asked for the subsystem. When the device cannot be opened, it logs a warning and
returns a usable system in **silent mode**:

* `AudioSystem::is_available()` returns `false`;
* `load_sound`, `load_music`, `play_sound`, `play_music` return
  `GiochiError::Audio` with a message saying
  the engine is in silent mode;
* volume, pause/resume/stop and every query remain safe no-ops.

**Why.** A game must not refuse to start because a container has no sound card, and
tests must be able to build an `AudioSystem` deterministically. A caller that
requires audio can check `is_available()` once at start-up and decide for itself.

**Consequences.** Every audio call site must be prepared for an `Err` even in code
that "obviously" has sound. That is the same discipline the C ABI already imposes
(`i32` return codes). `AudioSystem::silent()` exists so tests can assert the silent
behaviour without depending on the host.

---

## ADR-022 — The resource cache is keyed by the exact path string

**Context.** `"assets/player.png"`, `"./assets/player.png"` and an absolute path all
name the same file. Keying the cache by a canonicalised path would merge them.

**Decision.** Key by the string the caller passed. No canonicalisation, no
symlink resolution, no case folding.

**Why.** Canonicalising costs a filesystem round-trip on every `load_texture` — the
exact cost the cache exists to avoid — and still does not merge `"Player.png"` with
`"player.png"` on a case-insensitive filesystem. Predictable behaviour ("the same
argument returns the same handle") is worth more than implicit merging.

**Consequences.** A project that spells a path two ways uploads two textures. The
documented rule is simple enough to follow, and `ResourceManager::is_texture_cached`
lets a caller verify what the engine actually holds.

**Stale handles.** A texture destroyed behind the cache's back would leave the
manager handing out a dead handle. `ResourceManager` therefore validates every
cached handle against the registry on lookup and reloads when it is gone.

---

## ADR-023 — `Chunk`/`Music` are stored behind `Rc` in the handle registry

**Context.** `sdl2::mixer::Chunk` and `Music` own their `Mix_Chunk`/`Mix_Music` and
free them on `Drop`. `Music<'a>` carries a lifetime, but `Music::from_file` returns
`Music<'static>`, so it fits a `HandleRegistry`.

**Decision.** Both live in crate-private `HandleRegistry<Chunk>` and
`HandleRegistry<Music<'static>>`, exposed only as `SoundHandle`/`MusicHandle`. The
registries keep the SDL objects alive independently of any borrow, exactly like
textures (ADR-002).

**Why not a plain `HashMap<u64, Chunk>`.** `HandleRegistry` already guarantees the
two properties the ABI needs: `0` is never issued and handles are never reused, so a
stale sound handle can never play a new sound.

**Consequences.** Destroying a music handle also halts playback, because the mixer
must never keep a pointer to a freed `Mix_Music`. That is enforced in
`AudioSystem::destroy_music`.

---

## ADR-024 — The engine lends its subsystems to scenes; scenes never own them

**Context.** A scene needs the renderer, the input snapshot and the audio system.
Three designs exist: the scene owns them, the scene receives a context struct, or
the engine passes each one as a method parameter.

**Decision.** Every `Scene` callback receives exactly what it needs, borrowed from
the engine:

```text
update(&mut self, Time, &Input, &mut AudioSystem)
render(&mut self, &mut RenderContext)
```

Nothing is stored in the scene. The `Engine` remains the single owner.

**Why.**
* A `SceneContext` struct would have to bundle `&mut` references with lifetimes,
  which is exactly what R1 forbids on anything user-visible and what makes the C ABI
  singleton design necessary anyway (ADR-012).
* Letting the scene own the renderer would make the scene unmovable and the stack
  unflexible (`SceneManager` stores `Box<dyn Scene>`).
* Passing parameters keeps every scene a plain struct with no engine plumbing.

**Consequences.** `update` has four parameters. A scene that wants to play a sound
must do it in `update` (or store the handle and play it there); `render` cannot
reach audio, which is the right split: rendering is read-only for game state.

**Audio was added in phase 5.** Phase 0–4 declared `update(&mut self, Time, &Input)`.
The `mini_game` example immediately showed the gap: a scene could load a sound
handle but had no legal way to play it. Widening the signature before the C ABI and
the Lua binding exist is a one-crate edit; doing it later would break both.

---

## ADR-025 — Scene transitions are requests applied after the frame

**Context.** A scene must be able to end the game, pop itself (return to a menu) or
replace itself. Doing that from inside `render` would free the scene while it is
still drawing.

**Decision.** `Scene::transition()` is polled **after** `render` + `present`, and the
engine applies the answer:

| `SceneTransition` | Engine action |
|---|---|
| `Continue` | nothing |
| `Quit` | sets the loop's quit flag and leaves `is_running()` false |
| `Pop` | pops the top scene (its `on_exit` runs) |
| `Replace` / `Push` | logged as unusable from a transition value |

**Why `Replace`/`Push` cannot be applied.** A transition is a plain `enum`
(`#[repr(C)]`, no payload), so it cannot carry a `Box<dyn Scene>`. A scene that wants
to switch does it explicitly through `Engine::push_scene`/`replace_scene`, which take
the new scene. The transition enum stays ABI-friendly (a `u32` in C) and the awkward
"enum with a boxed payload" disappears.

**Runaway guard.** More than 10 000 transitions in one run returns
`GiochiError::Scene` instead of spinning forever. That only happens if a scene
returns a transition every single frame *and* the engine kept applying it, which is
a scene bug the engine reports rather than hangs on.

**Consequences.** A scene cannot free itself mid-frame. `Quit` reaches a coherent
state: after `run_current` returns, `is_running()` is `false` — a bug the phase-5
integration test caught in the first implementation, where the loop broke out but
left the flag set.

---

## ADR-026 — `Engine::run_current` is the single loop; `--frames` lives in the engine

**Context.** Every example and the demo need "run N frames and exit" so they can be
verified from a script. Implementing that per binary duplicates the loop and lets
each one drift.

**Decision.** `Engine` owns the loop and the frame limit:

* `Engine::run_current()` runs the scene stack; `Engine::run(scene)` replaces the
  stack first;
* `Engine::set_frame_limit(n)` / `clear_frame_limit()` control the automatic stop;
* `Engine::run_stats()` reports frames, steps, elapsed time and derived rates;
* `Engine::reset_quit()` re-arms the loop after a quit, for hosts that run one scene,
  return to their own UI, then run another.

**Why in the engine and not in the demo.** The frame limit is the mechanism every
smoke test depends on, so it must be in the library — otherwise `giochi-demo`,
`mini_game`, `audio_test` and `input_test` would each reimplement it and only the
tested one would be correct.

**Consequences.** `run_current` clears the limit only when the caller says so; the
limit persists across `reset_quit`, which is what a test wants. `giochi-demo --verify`
uses it to prove the full pipeline (texture loaded, sound loaded, audio device state)
in one frame.

## ADR-027 — The ARM64 gate is `cargo check`; linking is a separate, verified path

**Context.** Every phase gate runs
`cargo check --workspace --target aarch64-unknown-linux-gnu`, as the master prompt
specifies. While adding the release workflow in phase 6, a real cross build was
attempted for the first time, and it failed for two reasons that `cargo check`
cannot see:

1. `.cargo/config.toml` had no
   `[target.aarch64-unknown-linux-gnu] linker`, so Cargo used the host `cc` for the
   ARM64 target and the link died with
   `rust-lld: error: --fix-cortex-a53-843419 is only supported on AArch64`.
2. The `image`, `mixer` and `ttf` features of the `sdl2` crate link the *system*
   `SDL2_image`/`SDL2_mixer`/`SDL2_ttf`. The `bundled` feature builds core SDL2
   only, so nothing provided those three libraries for aarch64, and the link died
   with `cannot find -lSDL2_mixer`.

Neither is detectable by `cargo check`, which never links. The gate was therefore
green while the primary production target could not be built at all.

**Decision.**

* Fix the linker, permanently, in `.cargo/config.toml`. Host builds ignore it.
* Keep `cargo check` as the per-phase gate: it is fast, and the phase protocol asks
  for exactly that command.
* Add `scripts/build-aarch64.sh`, which performs a real cross **build** and asserts
  the resulting binaries are AArch64 ELF by inspecting them with `file`. It
  resolves the satellite libraries from `CROSS_SYSROOT` or from the Debian/Ubuntu
  multiarch directory, and fails with instructions when they are absent.
* Run it in the `cross-compile` workflow on every relevant push and in the release
  workflow for both targets, so the gap cannot reopen.

**Why not make the link part of the mandatory gate.** It needs ARM64 SDL2 packages
installed on the developer machine, which is a much heavier prerequisite than a
Rust target and a GCC cross compiler. The gate must stay runnable everywhere; the
link check runs where ARM64 libraries are guaranteed to exist.

**Consequences.** `docs/CROSS_COMPILE.md` documents both scripts and the verified
multiarch recipe. `README.md` no longer claims `scripts/check-aarch64.sh --release`
performs a link — it never did, and `--release` was simply forwarded to
`cargo check`.

## ADR-028 — A callback may use exactly what the engine lends it

**Context.** The C ABI is singleton-based (ADR-012): `giochi_render_draw_rect` has no
context parameter, so it must find the renderer somewhere. Inside a scene callback
the engine is already holding `&mut RenderContext`, so a nested lookup through the
singleton would either panic (`RefCell`) or be undefined behaviour (a second `&mut`
into an already-borrowed value).

The naive fix — a thread-local `*mut RenderContext` set for the whole run — is UB
under Rust's aliasing rules: the pointer outlives the `&mut` it was derived from and
is used after `clear`/`present` invalidated it.

**Decision.**

1. The **texture registry** became `Rc<TextureRegistry>` inside `RenderContext`
   (`RenderContext::shared_textures`). Every registry operation takes `&self`, so
   `giochi_texture_*` works from any context with no borrow at all.
2. `update` and `render` install the subsystems they were *given as parameters* into
   thread-local slots, and clear them when the callback returns. A pointer is only
   ever dereferenced while the reference it came from is alive and not used.
3. `on_enter`/`on_exit` are delivered by the C layer **outside** the engine borrow
   (`giochi_engine_run_scene` calls them around `Engine::run`; the deferred exit is
   delivered after the stack is emptied), so they can use everything.
4. Anything not lent reports `GIOCHI_ERROR_SCENE` with a message naming the callback
   the call belongs in.

The resulting matrix (also in `docs/C_ABI_CONTRACT.md` §3.8):

| Callback | Renderer | Input | Mixer | Textures |
|---|---|---|---|---|
| `on_enter` / `on_exit` | yes | — | yes | yes |
| `update` | — | yes | yes | yes |
| `render` | yes | — | — | yes |

**Consequences.** A scene can create textures anywhere but can only draw in
`render`, which the contract already required. `on_exit` fires once per
`giochi_engine_run_scene` call rather than once per stack residency, so a C host has
a simple, symmetric contract instead of the full Rust stack semantics. The engine's
`Scene` trait is unchanged: no existing scene had to be edited.

## ADR-029 — `Engine::step` shares the loop body with `run_current`

**Context.** The ABI publishes `giochi_engine_step(float frame_time)`: one frame,
caller-supplied frame time, no sleeping. `Engine::run_current` takes its frame time
from an internal clock and sleeps, and `Engine::set_frame_limit(1)` would abuse the
statistics and still ignore the parameter.

**Decision.** Extract the frame body into `Engine::run_frame(frame_time)`, returning
`FrameOutcome::{Continue, Transitioned, Stop}`. `run_current` keeps the loop, the
sleep and the transition guard; `Engine::step` runs one frame and accumulates
statistics without resetting them.

**Consequences.** There is exactly one implementation of the mandated frame order, so
`run` and `step` cannot drift. A host driving `step` in its own loop gets cumulative
`frames`/`steps`/`elapsed`, which is what an editor's profiler wants. The refactor
was verified by the existing `engine_smoke` test and by all five example smoke runs.

## ADR-030 — Lua gets capabilities, not a global engine

**Context.** The Lua callbacks run inside the engine's frame. `Scene::update` receives
`&Input` and `&mut AudioSystem`, `Scene::render` receives `&mut RenderContext`. A Lua
closure created once at start-up cannot capture those references, and the C ABI's
answer (thread-local raw pointers) would cost `#![forbid(unsafe_code)]`.

**Decision.** Each callback is invoked inside `Lua::scope`, with the subsystems it is
allowed to touch wrapped in short-lived userdata and passed as arguments:

```lua
update = function(time, input, audio) ... end,
render = function(gfx) ... end,
```

`mlua` invalidates scoped userdata when the scope drops, so a capability stored in a
global raises a Lua error instead of dereferencing a dead borrow. The texture registry
is the exception: it is `Rc`-shared, so `Texture` userdata can be created and freed
anywhere, including from the garbage collector.

**Why not a command buffer.** Deferring draw calls would keep the API safe and free of
`unsafe`, but it also defers every error to the end of the frame, adds an allocation
per draw and makes the API second-order. Immediate mode with a scope costs one small
allocation per callback and keeps errors where they happen.

**Why not `unsafe` `*mut` like the C ABI.** The C ABI has no choice: a C caller has no
lifetime to check. Lua does — `Lua::scope` is exactly that check. Using `unsafe` here
would be opting out of a guarantee that is available.

**Consequences.** The binding is not a thin wrapper: `update` and `render` have a
different shape from `Scene`. That is deliberate and documented in
`docs/LUA_BINDING.md`. The app owns the engine and everything used outside the loop,
which is why `app:` methods raise "the app is busy" if called mid-frame, and why
`giochi.quit()` is a module function rather than a method.

## ADR-031 — `Texture` freed by `Drop`, `Sound`/`Music` by the app

**Context.** R2 requires explicit lifetimes and no RAII *at the C boundary*. Lua has a
garbage collector, and a script that forgets `destroy` would leak for the life of the
process.

**Decision.** `Texture` frees its handle from `Drop` **and** from `:destroy()`, both
idempotent. `Sound` and `Music` are freed only by `app:destroy_sound`/`destroy_music`
or at process exit.

**Why the asymmetry.** `Drop` needs to reach the registry. Textures have one, shared
and safely reachable from anywhere (`RenderContext::shared_textures`). The mixer is
owned by the engine, so a `Drop` for `Sound` would need the engine — which does not
exist at collection time and would be borrowed during a frame.

**Why `Drop` does not violate R2.** R2 governs the *C boundary*, where a caller has no
destructor semantics to rely on. In Lua, finalisation is guaranteed by the language, so
using it is the idiomatic expression of the same rule: every handle has exactly one
owner and is released exactly once. The explicit `:destroy()` still exists for
determinism, and `docs/LUA_BINDING.md` §6 states both.

**Consequences.** `mini_game.lua` ends with `app:texture_count() == 0`; the reference
game and both integration tests assert it. Sounds and music are process-scoped, which
matches how a scripted game uses them.

## ADR-032 — The C-shaped rules are checked by a test, not by review

**Context.** R1 and R3 are invariants about *every* public item: `#[repr(C)]` on every
user-visible type, `_reserved: [u32; N ≥ 4]` as the last field of every `#[repr(C)]`
struct, no `Rc`/`Arc`/`Box`/`String`/`Vec`/`HashMap` in a public field, no generic or
explicitly-borrowing public function. A reviewer checks the code in front of them; a new
module, a new field or a new `pub` helper can break the rule silently, and the failure
only appears when a C consumer tries to use the type — months later, in another language.

**Decision.** `giochi-engine/tests/c_shape.rs` reads the crate's own source and fails the
gate on any violation. It runs as part of `cargo test`, so it needs no extra tooling and
no CI step of its own. The scan is textual rather than `syn`-based, because the codebase
is `rustfmt`-formatted and a readable 200-line test beats an extra dependency.

**What the test deliberately allows.**

* **Private `_reserved`.** R3 asks for the space, not for the visibility. A private
  padding field occupies the same bytes and is strictly better: a C caller cannot
  corrupt padding it was told to ignore.
* **`#[repr(C)]` enums without a tail.** R3 names structs. A C enum is the size of its
  discriminant, a reserved tail would need a variant, and the ABI maps these to plain
  `int`s anyway (`docs/C_ABI_CONTRACT.md` §3).
* **`GiochiError`.** R4 requires a `thiserror` enum with `String` payloads that never
  crosses the boundary. It sits in an allow-list that also demands the cited rule, and a
  second test asserts every entry names a real type and a real rule, so the list cannot
  rot into a way of silencing failures.

**Why the test checks itself.** `the_scanner_finds_the_crate_types` fails if the scan
stops finding the types it is meant to check, and the allow-list test fails if an entry
goes stale. Without that, a refactor that moved every file would turn the whole suite
green and prove nothing.

**Consequences.** The audit that produced this ADR found three real violations, fixed in
the same change: `FrameClock` had neither `#[repr(C)]` nor `_reserved`, and
`SceneManager` had `_reserved` but no `#[repr(C)]`. Both are marked `#[repr(C)]` now,
with `FrameClock` gaining its reserved tail. Verified by breaking the rule on purpose
(removing `#[repr(C)]` from `Sprite`, shrinking `RunStats::_reserved` to `[u32; 2]`):
each failure names the file, the line and the rule.

## ADR-033 — The MSRV is verified, and it is not the one the prompt suggested

> **Superseded in part by ADR-046:** the method stands, the number does not. Upgrading
> `mlua` to 0.12 moved the Lua binding's floor to 1.88; the measurement below covered a
> workspace that had a single floor, which is no longer the shape of the project.

**Context.** The workspace declared `rust-version = "1.75"`. Nothing checked it. A
declared MSRV is a promise to whoever is on an older toolchain: cargo will refuse to build
with a clear message instead of failing somewhere inside a dependency.

Probing it (`cargo +1.75.0 build --workspace`, then 1.79, 1.82) shows the promise was
already false:

* `mlua 0.10.5` requires rustc **1.79**;
* `size_of` as a bare prelude function needs **1.80** (used by `tests/abi_layout.rs`);
* 1.79 fails, **1.82 builds the whole workspace**.

The prompt's own dependency list (`mlua = "0.10"`) makes 1.75 unreachable, so the
specification contradicts itself here; the declaration is what has to change.

**Decision.** `rust-version = "1.82"`, with a comment saying how it was measured and that
bumping a dependency requires probing again. The README's prerequisite row names the same
number.

**Why not keep 1.75 and pin `mlua` lower.** Downgrading the reference binding to satisfy a
number nobody uses would trade a real capability for a cosmetic claim. The honest fix is to
publish the floor the project actually has.

**Consequences.** Anyone on 1.75–1.81 now gets cargo's clear "requires rustc 1.82" message
instead of a confusing failure inside `mlua`. The floor is a measured value, not a guess:
1.79 was tried and failed, 1.82 was tried and passed.

## ADR-034 — Optional image decoders are probed, never assumed

**Context.** `ensure_image_subsystem` asked SDL_image for `PNG | JPG`. `IMG_Init` is
all-or-nothing: it fails if *any* requested flag cannot be satisfied. On a console image
`libSDL2_image` can be built with no external codec at all — it links only `libSDL2`,
`libm` and `libc`, and the PNG and JPEG entry points are compiled as "not supported"
stubs. On such a target the engine's initialisation failed, file-based texture loading
was declared dead, and the log blamed SDL_image for what was really one missing codec —
while BMP, TGA, PNM and QOI kept working, because those decoders are built in and need
no flag.

The failure is invisible on a desktop, where the distribution's `libSDL2_image` always
has both codecs, so nothing in the desktop test suite could have caught it.

**Decision.** Open the subsystem with `InitFlag::empty()`, which fails only if
SDL_image itself is unusable, then probe `PNG` and `JPG` separately and warn once per
missing decoder. Formats that need no flag need no second step.

**Why "ask for everything and accept the failure" is not enough.** A flag set is a
*request*, and a single failure cannot distinguish "no SDL_image" from "no PNG" from
"no JPG". Probing one flag at a time is the only way to learn what a given build has.

**Consequences.** A codec-less target loads BMP assets and logs exactly which formats it
cannot decode, instead of refusing to start. BMP is the safe deployment format for such
images ([KMSDRM.md](KMSDRM.md) §8.4), and `--verify` reports the live texture count so a
mis-shipped PNG shows up on the first run rather than as an invisible sprite.

## ADR-035 — The drawable size is authoritative, not the configured size

**Context.** `EngineConfig::width`/`height` were logged as if they described the window.
On a desktop they do. On KMSDRM they do not: the backend is fullscreen-only, binds the
panel's native mode and silently ignores the requested size. Asking for 1280x720 on a
640x480 panel produces a 640x480 drawable with no error, no warning and no scaling. A
scene laid out for 1280x720 is cropped, and the startup log agrees with the configuration
rather than with the screen — which is the worst possible combination for debugging.

**Decision.** The engine reads the real drawable from the renderer once the window
exists, reports that in the startup line, and logs an extra
`requested WxH, backend opened WxH` line when the two differ.
`giochi_render_size` and `RenderContext::size()` keep returning the real drawable — they
always did — so the API and the log now tell the same story.

**What is deliberately not done.** No scaling is attempted and the requested size is not
silently rewritten into the config. Games read `RenderContext::size()` and lay out
against it. Auto-scaling would hide the mismatch behind a transform and make the same
game code behave differently on KMSDRM and on a desktop.

**Consequences.** The mismatch becomes a logged fact on the first frame instead of a
mystery on the panel. Two checks moved with it: the C smoke test no longer asserts the
requested render size on kmsdrm, and `--quadro` screenshots are documented as panel-sized
([KMSDRM.md](KMSDRM.md) §8.3).

---

## ADR-036 — Assets ship as PNG plus a BMP twin, resolved at load time

**Context.** ADR-034 makes the engine tolerate a codec-less `libSDL2_image`, but
tolerating it does not make the repository runnable there. `assets/` held only
`player.png` and `checker.png`, so on the R35S — whose `libSDL2_image` links only
`libSDL2`, `libm` and `libc` — a plain checkout could not run its own demo:
`load_texture("assets/player.png")` failed with "Unsupported image format". The
hardware run only worked because a hand-converted BMP had been deployed **renamed to
`.png`**, which is a lie the format auto-detection happened to accept.

**Decision.** Every asset is committed twice, `<name>.png` and `<name>.bmp`, with
identical pixels. The shipped consumers try the PNG first and fall back to the BMP
when loading fails: the demo, the Lua reference game, and both ABI smoke tests
(`c_smoke.c`, `python_smoke.py`). `scripts/png-to-bmp.py` regenerates the twins from
the PNGs — `--check` compares bytes and `scripts/gates.sh` runs it — and
`giochi-engine/tests/asset_formats.rs` decodes both through SDL and compares sizes.

The Rust examples under `giochi-engine/examples/` still name the PNG directly: they
are host-side teaching code, and the two reference games already show the pattern.

**What is deliberately not done.** No capability query was added to the public API.
`Renderer::image_formats()` would need a C-shaped return type, `_reserved` padding and
a documented lifetime for a bitmask that saves one failed `IMG_Load` per asset. No
auto-conversion happens at runtime either: converting on the device would mean
shipping a decoder to the platform that lacks one.

**Why not BMP only.** BMP is the safe deployment format, but it is 22× larger here
(4.2 KB against 194 bytes for a 32x32 sprite) and PNG is what every other consumer of
`assets/` expects. Keeping both costs 20 KB of repository and buys "works on both".

**Consequences.** Adding an asset means running `scripts/png-to-bmp.py assets/new.png`
and committing both files; the test fails loudly if that step is skipped. The 32-bit
`BI_BITFIELDS` + `BITMAPV4HEADER` form is used so the alpha channel survives — SDL
decodes it with no external library.

---

## ADR-037 — 3D is a separate crate, not a render backend

**Context.** The v2 scope was 2D-only (ADR-005), which named the sanctioned path for
3D: `giochi-engine-3d` with EGL + GLES, never `sdl2::render`. Phase 9 arrives through
extension v2.1, which builds exactly that. The question it forces is the one ADR-005
deferred: how do the two renderers relate?

**Decision.** Two crates, two renderers, no shared abstraction.

* `giochi-engine` keeps `sdl2::render` and is not modified except for additive
  window/GL helpers.
* `giochi-engine-3d` drives GLES through EGL via SDL2's window. It depends on
  `giochi-engine` for `Platform`, `Window`, input and audio — not for `render`.
* A game chooses one. There is no `RenderBackend` trait, no runtime switch, no
  "unified" context.

**Why not one abstraction.** A trait over `sdl2::render` and GLES would have to expose
the union of both: texture creation, state, pipeline and batching for GL; canvas
semantics for SDL. Every 2D caller would pay for concepts it never uses, and the
trait would be frozen before a single line of 3D existed — the exact failure ADR-005
was written to avoid. The overlap that actually exists (window, input, audio, handles)
is shared by sharing those modules, not by abstracting the renderer.

**What was added to the 2D crate, and why it is additive.** `Window::new_opengl`,
`Window::sdl_window` and `Platform::video_subsystem` are new `pub` items. None changes
an existing signature, so no 2D caller recompiles differently and `GIOCHI_ABI_VERSION`
does not move. `new_opengl` exists because `SDL_WINDOW_OPENGL` must be set when the
window is built, and the 2D `Window::new` deliberately does not set it: a window with
that flag plus a 2D renderer makes some drivers choose the software path.

**Consequences.** The two crates can be versioned and broken independently. A bug in
one cannot be fixed by the other's test suite, which is why the golden rule of the 3D
extension is "3D must never regress 2D": the 2D gates run unchanged in every 3D phase,
and the 3D crate has its own.

---

## ADR-038 — GLES 2.0 by default, 3.0 opt-in

**Context.** The ARM64 handhelds this project targets (RK3326 class, R35S/X35H) ship
drivers built for a fixed-function pipeline. Asking for GLES 3.0 on them fails, or —
worse — succeeds and then breaks on the first call that relies on a 3.0 feature. On a
desktop the driver answers 3.2 happily, so a bug that only appears on the console is
invisible during development.

**Decision.** Request GLES 2.0 unless `GIOCHI_GL_VERSION=3` is set. Detect the version
the driver actually returned, expose it as `RenderContext3D::gles_version()` and
`supports_gles3()`, and require every 3.0-only path to check the latter.

**Why detection, not trust.** The `GL_VERSION` string is not portable: Mesa reports
`OpenGL ES 3.2 Mesa ...`, some embedded drivers report `OpenGL ES 2.0 build ...`, and a
few report the fixed-function profile `OpenGL ES-CM 1.1`. The parser takes the first
integer it can find, treats `>= 3` as 3.0 and `2` as 2.0, and falls back to the
*requested* version when the string is unparseable — so an unusual driver is never
silently downgraded to a version the caller did not ask for.

**What is deliberately not done.** No extension allowlist and no feature flags are
exposed yet. `OES_vertex_array_object` is the one that matters and phase 11 handles it
inside the mesh code; exposing it now would promise a compatibility surface before the
first mesh draws.

**Consequences.** A shader written for `#version 300 es` will fail to compile on the
default context — deliberately, and with the driver's full log (see R10). Requesting
3.0 on hardware that has it is one environment variable away, and the fallback is
logged rather than silent.

---

## ADR-039 — 3D uses an opaque engine pointer, unlike the 2D ABI v1

**Context.** Part I of the C ABI hides a single engine-owned renderer behind
`giochi_render_*` functions, with no opaque context pointer in the header (ADR-012).
3D cannot follow that shape: `RenderContext3D` holds a `glow::Context` and an SDL
`GLContext`, neither of which has a C representation, and its size legitimately changes
between releases.

**Decision.** `GiochiEngine3D` is an opaque, forward-declared struct in `giochi.h`. The
caller never sees a layout; every function takes or returns a pointer. Creation returns
`NULL` on failure, because a caller cannot read an error code from an engine it does
not have — the same reason `SDL_CreateWindow` returns `NULL`.

**Why the divergence is safe.** Part I is unchanged, so existing consumers keep
working and `GIOCHI_ABI_VERSION` moves only when part II ships (phase 14). The two
shapes coexist because they never describe the same object: `giochi_render_*` is the
global 2D canvas, `giochi_engine3d_*` is an instance the caller owns.

**Consequences.** 3D callers have explicit lifetime management they do not have in 2D
(`giochi_engine3d_create` / `_destroy`). That is the correct trade: a 3D engine owns a
GPU context, and pretending otherwise would hide the expensive object behind global
state.

---

## ADR-040 — Lighting is one directional light on the renderer, Blinn-Phong, with a CPU normal matrix

**Context.** Phase 13 asks for directional Phong (ambient + diffuse + specular). Three
choices are not obvious and each has a cheap-looking alternative that fails later.

1. *Where the light lives.* Per mesh, per shader, per draw call, or per frame?
2. *What "direction" means.* The vector the light travels, or the vector towards it?
3. *How normals reach world space.* `mat3(u_model)` as the phase 11 flat shader already
   did, or an inverse-transpose computed somewhere.

**Decision.**

**One light, on `RenderContext3D`, sanitised on assignment.** `set_light` stores a
clamped `DirectionalLight`; every draw uploads it. Per-mesh lights would need a
registry, a handle and a lifetime for something every scene in this repository sets
once, and the per-draw cost is five uniforms either way. A scene that needs more than
one light bakes the extra ones into its vertex colours, which is what GLES 2.0 games of
this size have always done.

**`direction` points the way the light travels.** The shader negates it once. The
alternative convention is equally common, and that is exactly why it is written down
twice — in the struct docs and in `docs/3D.md` — instead of being inferred from the
shader.

**The normal matrix is `transpose(inverse(mat3(model)))`, computed on the CPU in
`Mat4::normal_matrix()`.** GLSL ES 1.00 has no `inverse()`, so it cannot be done in the
shader; `mat3(u_model)` is what the `flat` shader uses and is only accidentally correct
because nothing in phases 9–12 scaled an object non-uniformly. A singular model matrix
(a collapsing animation passing through a zero scale) yields the identity and a warning,
matching `Mat4::inverse`.

**Blinn-Phong (half vector) rather than classic Phong (`reflect`).** One `normalize`
instead of a `reflect` and a `pow`, and it does not degenerate when the eye sits near
the mirror direction — which is precisely where a player looking at a highlight is.

**Consequences.** `BuiltinShader::Phong` is additive: `flat` and `textured` are byte
identical to phase 11, so the validated 2D and 3D paths cannot regress because a light
was added. `mini_fps` switched to `phong`; `ball_balance` kept `flat` because its CI
colour thresholds are tuned to it and the ball is a sphere seen through a uniform
scale, where the flat shader's `mat3(u_model)` is exact.

**Verified by.** `giochi-engine-3d/tests/lighting.rs`, which reads the framebuffer back
and asserts the shading rather than the call sequence: a sphere is brighter above its
centre than below it under a downward light, that relationship inverts when the light
does, the specular term raises the peak, a red light zeroes the green and blue channels,
and a cube saturates under a downward light while going black under an upward one.

---

## ADR-041 — Four part-II functions act on an implicit "current 3D engine"

**Context.** The contract spells the mesh and shader calls without an engine parameter:

```c
int32_t giochi_mesh_load_obj(const char* path, GiochiMeshHandle* out);
int32_t giochi_mesh_destroy(GiochiMeshHandle mesh);
int32_t giochi_shader_load(const char* vert, const char* frag, GiochiShaderHandle* out);
int32_t giochi_shader_destroy(GiochiShaderHandle shader);
```

But a mesh is a GL object: the vertex/index buffers were created by a particular
`RenderContext3D`, and destroying one needs that context current. So these four functions
have to know *which* engine they act on, and the signature deliberately does not say.

The alternatives were both worse. Changing the signatures breaks the contract that part I
proved is worth keeping stable, and it makes every call four words longer for a parameter
that is almost always the same value. A process-wide registry of (handle → engine) would
be a second source of truth that has to stay in step with the renderer's own registry, and
would silently leak when an engine is destroyed with handles outstanding.

**Decision.** They act on the **most recently created engine on the calling thread**, held
in a thread-local pointer set by `giochi_engine3d_create` and cleared by
`giochi_engine3d_destroy`. Creating a second engine on the same thread is **refused**
(`NULL`, `GIOCHI_ERROR_INVALID_ARGUMENT`) rather than allowed to retarget them.

**Why refusing is the important half.** Without it, "most recently created" would be a
rule a caller could break by accident: create engine A, create engine B, destroy a mesh
made by A, and the destroy would look in B's registry, find nothing, and report
`INVALID_HANDLE` for a handle that is perfectly valid. With one engine per thread the
mapping is a bijection and the implicit parameter is unambiguous. The cost is that a
thread cannot drive two independent 3D scenes; that is the same cost part I already
accepted (ADR-012), and the workaround is the same — one engine, two views.

**Consequences.** A caller that wants several engines uses several threads, one each. That
is a legitimate pattern and the thread-local makes it work without any locking. The five
functions that *do* take an engine pointer (`begin_frame`, `end_frame`, `clear`,
`draw_mesh`, `destroy`) still validate nothing about the pointer's provenance beyond
non-NULL: an opaque handle in C is only ever as good as its owner's bookkeeping.

---

## ADR-042 — Phase 15 profiles with a feature-gated hand-rolled overlay, not egui/puffin

**Context.** The performance extension suggests `puffin` plus `egui`/`egui-sdl2` for
the phase-15 profiler, and explicitly allows a manual SDL overlay if the GUI crates
do not work on ARM64. Two facts of this codebase push that decision earlier than a
portability failure would:

1. The 2D renderer is the SDL `render` API, chosen so the KMSDRM path needs no
   OpenGL (ADR-037). `egui-sdl2` integrates through an OpenGL context; adopting it
   would make the 2D path depend on GL and on EGL/GBM behaviour on the console.
2. The production image is a minimal Buildroot rootfs. A GUI crate tree and a font
   asset are both real costs on that image, and the overlay is a developer aid, not a
   game feature.

`puffin` alone would give scopes, but not the frame-window aggregation, the C-ready
`FrameStats` shape that phase 18c needs, or the overlay. The project already has a
rule for this: measure with the simplest instrument that can produce a number.

**Decision.**

- Profiling is the `profiling` Cargo feature, with **no new dependency**. With the
  feature off, every `Profiler` method is an empty inlined body, the renderers do not
  increment counters, and the overlay returns immediately.
- `Profiler` measures scopes with `std::time::Instant` and keeps the last
  `FRAME_WINDOW` (60) samples in `Mutex<Vec<FrameStats>>`. The mutex is required by
  the extension and is uncontended; it is locked once per frame, never while drawing.
- `FrameStats` stores time as `u64` nanoseconds, not `Duration`. `Duration` has no
  guaranteed C layout; `GiochiFrameStats` in phase 18c is specified with
  `frame_time_ns: u64`. The Rust type therefore uses the ABI-ready representation and
  offers `frame_time()`/`frame_time_ms()` accessors for ergonomics.
- The overlay is drawn with `sdl2::render` from a 5x7 bitmap font authored in
  `src/perf/text.rs`, rasterised into **one persistent** RGBA texture that is updated
  in place. It refreshes at 1 Hz (the FPS number is already a 60-frame average) and
  toggles with `F1`; `Engine` starts it visible when the feature is compiled in. The
  sample and the summary are read only on a refresh, not on every frame. Panels
  narrower than 800 px use the 1x font, which is four times less pixels to upload.
- Audio call time is accumulated by the mixer itself in a `Cell<u64>` (the scene
  receives `&mut AudioSystem` directly, so there is no wrapper to time); the 3D
  renderer counts draws, meshes and vertices under its own forwarding `profiling`
  feature.

**Why the four named scopes and not an arbitrary tree.** The overlay has to answer
"where did the frame go" for the systems this engine actually has: update, 2D render,
3D render and audio. Unknown scope names are still accepted and accumulated in
`other_ns`, so a host is not blocked; a call-tree UI is not worth a dependency for
four rows.

**Consequences.** There is no flamegraph, no per-scope nesting display and no GPU
timer (GLES 2.0 and `sdl2::render` expose none). `gpu_time_hint_ns` stays zero. The
overhead at the 1000-sprite baseline is **≤1.1 %** on x86_64 and, on the PX30,
**0.56 %** of wall time with the panel hidden and **1.94 %** with it visible; that is
inside the extension's 2 % budget. The measurements also found the limit of the
approach: at 20000 sprites the per-draw counter increments cost ~5 % of CPU and the
panel pushes a 39.8 FPS run to 35.7 FPS. That stress point is exactly what phase 16's
batching removes; the budget is specified for a normal frame, and this is recorded in
`docs/PERF_LOG.md` rather than hidden. Because Cargo cannot say "on in debug, off in
release" as a default feature, `profiling` is explicitly opt-in in every build, which
is also what the phase-15 acceptance command uses.

**Verified by.** `perf/frame_stats.rs` and `perf/profiler.rs` unit tests, the
`profiler_smoke` integration test (counts, percentiles, overlay pixels, no texture
leak), the `context_smoke` 3D counter test, and the off/on comparison on x86_64 and on
the PX30 in `docs/PERF_LOG.md`.

## ADR-043 — 2D batching merges consecutive texture runs, and the atlas is a shelf packer

**Context.** Phase 16 has to turn "one `SDL_RenderCopy` per sprite" into "a few
`SDL_RenderGeometry` calls". Two facts constrain the design:

1. SDL's 2D renderer has **no depth buffer**: overlapping draws composite in
   submission order. Any reordering is therefore visible, not just slower or faster.
   A "sort the frame by texture" batcher changes what a game looks like whenever two
   sprites overlap, silently, and no test would catch it because the pixels are
   right for a different scene.
2. `SDL_RenderGeometry` takes one texture per call. There is no multi-texture batch
   in the 2D API — that is what the 3D path's instancing work (phase 17) is for.

**Decision.**

- `RenderContext::draw_texture` queues a quad into a `SpriteBatch`. The batch splits
  the queue into **runs of consecutive quads that share a texture**, and
  `flush_batch` issues one `render_geometry` call per run, in submission order. A
  texture change starts a new run; nothing is ever reordered. A scene that draws its
  sprites grouped (a tilemap, then entities) collapses to one call per group; a scene
  that interleaves ten textures gets ten calls per ten sprites, which is the old cost
  and is documented rather than hidden.
- Indices in each run are **run-relative**. `SDL_RenderGeometry` validates them
  against the vertex slice it is handed, so absolute offsets into the whole batch made
  every run after the first fail to parse. This was a real bug, caught by the
  "later draw must stay on top" test.
- `flush_batch` is called by `present`, by `read_pixels` (which is why it became
  `&mut self`), by `clear`, by every unbatched primitive (`fill_rect`, `draw_line`,
  `draw_point`, `draw_texture_ex`, `draw_texture_immediate`), by `destroy_texture`,
  by `clear_resource_cache`, by `set_batch_config`, and by `Engine::step` at the end
  of its 2D scope. So no public method can be observed with work still queued.
- `DEFAULT_MAX_SPRITES` is **1024**, not "as many as fit". A single `render_geometry`
  call of several thousand quads is *slower* than the same quads in chunks on the
  software renderer: it sets up the vertex array per call and then rasterises each
  triangle with per-vertex interpolation, instead of the fast blit path
  `RenderCopy` uses. Measured at 5000 sprites, `software`: 1024 quads/call 28.5 ms,
  4096 quads/call 44.9 ms, 8192 44.3 ms. On `opengl`/`opengles2` the limit makes no
  measurable difference (5000 sprites: 1.215 ms at 4096, 1.213 ms at 1024).
- `draw_texture_immediate` keeps the old `RenderCopy` path. `draw_texture_ex`
  (rotation, mirroring) also stays unbatched: SDL rotates around the centre of the
  destination rectangle, and reproducing that in four CPU-computed corners is not
  worth it for the handful of rotated elements a 2D UI has.
- `TextureAtlas` is a **shelf packer with 1 px padding**, sorted by height, rounded up
  to power-of-two dimensions, capped at `ATLAS_MAX_SIZE` (4096, the smallest maximum
  texture size the targets guarantee — GLES 2.0 only requires 2048). Regions carry
  both the normalised UV rectangle and the pixel rectangle, so a caller can either
  draw with `src` in pixels or hand the UVs to a custom shader. The atlas owns one
  texture in the normal registry; it is destroyed like any other. `from_images` takes
  paths, `from_rgba_images` takes buffers, and both share the same packer, padding
  rules and duplicate-name check.
- **The public API does not change (R12).** `giochi_render_draw_texture` still queues
  a quad; C consumers, Lua bindings and existing games get the speed-up without
  recompiling. `SpriteBatch`/`SpriteBatchConfig`/`TextureAtlas` are additive, and
  their fields are `#[repr(C)]` with a reserved tail like every other public struct.

**Why not an atlas-only design ("every sprite must be in an atlas").** Most games
already load PNGs by path and would have to be rewritten. Batching by run costs one
comparison per quad and helps those games immediately; the atlas is then an *extra*
win for content that wants one upload.

**Consequences.** Memory per batch is `max_sprites * (4 vertices + 6 indices)`;
1024 sprites is 4096 vertices and 6144 indices, about 160 KiB of vertex data, reused
across frames. A texture destroyed while its sprites are still queued silently drops
those sprites (`destroy_texture` flushes first, so this only happens if the handle
died some other way) and logs at debug level. There is no multi-texture batch, no
sorting, and no z-order API change. `SpriteBatch` is `#[repr(C)]` but not part of the
C ABI, so its layout is not frozen.

**Measured outcome.** See `docs/PERF_LOG.md` "After Phase 16". The short version:

- Draw calls: N → 1 for a one-texture scene at 1000 sprites on every backend.
- `opengl`, phase-15 scene: `render2d` 0.403 → 0.131 ms (**3.08x**), whole frame
  2390.8 → 6765.5 FPS (**2.83x**). Whole-field scene: **4.49x** FPS.
- Criterion bench: 737 → 191 µs at 1000 sprites (**3.86x**).
- PX30 (`opengles2`): `render2d` at 20000 sprites **28.495 → 22.853 ms (−19.8 %)**;
  ten interleaved textures vs an atlas at 5000 sprites **10.8 → 58.6 FPS (5.4x)**.
- `software` renderer, whole-field scene: **−3.1 %** at 1000 sprites. Batching is not
  free there, because that backend's geometry path is a triangle rasteriser and its
  `RenderCopy` is a fast blit. It is inside the 10 % threshold, the cause is named, and
  a host on that backend can set a batch of 1 or use `draw_texture_immediate`.

A run of one quad is drawn with `RenderCopy`, not `render_geometry`: a single sprite has
nothing to merge, and the copy is cheaper. A run of two or more is geometry.

**Verified by.** 17 unit tests in `render/batch.rs` (run boundaries, run-relative
indices, single-quad runs keeping their rectangles, source clipping shrinking the
destination, capacity, reserved tail), 10 in `render/atlas.rs` (shelf packing,
non-overlap and padding, power-of-two sizing, in-memory validation), the
`render_batching` integration test (1000 sprites → 1 call, pixels identical to the
immediate path, submission order preserved, culling, auto-flush at the limit, file and
in-memory atlas → 1 call, no texture leak) and the criterion benchmark
`benches/sprites_2d.rs`.

## ADR-044 — Instancing is detected at runtime for three providers, and upscaling is bilinear

**Context.** Phase 17 asks for instanced rendering, static mesh batching and optional
resolution scaling. Three facts decided the design, and two of them contradict what the
plan expected.

1. **The extension the plan named is not the one the hardware has.** The extension
   suggested `GL_ANGLE_instanced_arrays` and warned that "not every ARM64 driver exposes
   it". Measured, *neither* target exposes it: the PX30 (Mali-G31/Mesa 24.0.0 Panfrost)
   and the x86_64 development machine (RX 580/Mesa 26.0.8 radeonsi) both report
   `GL_EXT_instanced_arrays` + `GL_EXT_draw_instanced` and no ANGLE, and no
   `GL_OES_draw_instanced` either. Detection is not a nicety here — a detector written to
   the plan would have fallen back on 100 % of the available hardware, and the phase would
   have "shipped" at 1.0x with every test passing.
2. **GLES 2.0 guarantees only eight vertex attributes.** A `mat4` per instance consumes
   four slots and the mesh uses three, which is seven — one spare. The plan warned this
   could overflow and suggested packing a quaternion plus a position (7 floats) and
   rebuilding the matrix in the shader. At eight slots it fits, and reconstructing a
   matrix per vertex would cost more than the slot it saved.
3. **FSR is out of reach, not merely optional.** FSR 1.0 is a compute-shader pair and
   GLES 2.0 has no compute; FSR 2.x needs motion vectors and temporal accumulation. The
   plan already said this; the ADR records *what was done instead*, because "FSR-like"
   is a claim a reader will test against the code.

**Decision.**

- **Three providers, detected once at context creation.** `InstancingSupport` is
  `Core` (GLES 3.0, through glow), `Angle` or `Ext` (both loaded with
  `SDL_GL_GetProcAddress`), or `None`. `GlContext` queries `GL_EXTENSIONS` eagerly —
  the string is only valid while the context is current — and loads the entry points
  while the SDL window is still in scope. Checking `supports_gles3()` first means a
  GLES 3.0 context never needs a symbol lookup.
- **A fourth state is deliberate: advertised extension, null entry point.** The detection
  logs a warning and moves to the next provider rather than trusting the string. A driver
  bug there would otherwise turn into a call through a null pointer.
- **The model matrix arrives as four `vec4` attributes (3..6), column-major.** They are
  bound by name before linking, like the mesh attributes, so the numbering is one table
  rather than two. `Program::is_instanced` is answered by `glGetAttribLocation` **after
  linking**, not by reading the source: a shader that declares an attribute and never
  reads it is optimised away, and the question is "will this program accept it".
- **The instanced path binds no VAO.** `glVertexAttribDivisor` is vertex-array state;
  setting it on a mesh's VAO would leave the divisor on for that mesh's next ordinary
  draw, where attributes 3..6 would read from a buffer that is not bound. Seven
  `vertexAttribPointer` calls per instanced draw is nothing beside the N draws it
  replaces, and the code resets the divisors and disables the slots afterwards because
  `bind_vertex_array(None)` does not.
- **`draw_instanced` returns the number of backend draw calls it issued** — 1 with a
  provider, `instances.len()` without, 0 for an empty batch. The fallback is not an
  error; it draws the same picture through the ordinary path. Returning the count is
  what lets a caller (and a test) tell the two apart instead of inferring it from the
  frame rate.
- **`StaticBatch` bakes transforms and lives in the ordinary mesh registry.** The result
  is drawn with `draw_mesh_colored`, so nothing downstream learns that a batch exists,
  and it is destroyed, counted and released like any other mesh. Normals go through
  `Mat4::normal_matrix` and are renormalised on the CPU, because the inverse-transpose
  changes their length under a non-uniform scale.
- **Upscaling is a bilinear full-screen quad, not a shader effect.** `GL_LINEAR` on the
  colour attachment does the filtering in the texture unit; the pass is four lines of
  GLSL and one `draw_arrays`. The renderer reports the **low-resolution** size from
  `drawable_size` while a scale is set, so the camera's aspect ratio follows
  automatically — the same "the real surface is not what you asked for" rule KMSDRM
  forced in phase 9, reused rather than special-cased. `read_pixels` runs the upscale
  first, so a capture is the picture the player sees.

**Why not sort the scene into batches automatically.** Deciding what is static is a
question about the game's future, not about the geometry: an obstacle that will be
knocked over next frame is indistinguishable from a wall today. Baking the wrong thing
does not slow the frame down, it freezes the object in place. The API therefore makes
the caller say it, and the demo shows the split: 48 immobile obstacles and crates in two
batches, 100 cubes that exist to be instanced left out.

**Consequences.**

- No instancing on a driver with only `GL_EXT_draw_instanced`: it supplies an instance
  count but no per-instance attributes, which is the entire mechanism. Such a driver gets
  the loop, at the loop's speed, and `draw_instanced` says so in its return value.
- A batch cannot animate, cannot change shader, and is expensive to rebuild. That is the
  documented contract, not a limitation to work around later.
- The batch has one colour. A scene with two materials becomes two batches — still a
  large win, and the honest description of what "50 meshes → 1 draw call" means.
- `Mat4` is 80 bytes on the wire and the driver wants 64, so the instance buffer is
  repacked every draw instead of cast. A stride mismatch would read every instance from a
  wrong offset and draw garbage rather than failing, so the repack is asserted by a test
  that checks the translation column lands at `data[12..15]`.
- Upscaling only helps a **fill-bound** frame. Measured: +61.3 % at 0.75 on the PX30
  (5000 cubes, 30.0 → 48.4 FPS) and **−29.6 %** on the x86_64 discrete GPU at 100 cubes,
  where the frame is submission-bound and the extra pass is pure cost. A host that turns
  it on unconditionally is choosing to be slower on a fast machine.

**Verified by.** 6 pixel-level tests in `tests/instancing.rs` (instanced frame identical
to the loop within 2 % of pixels, the translation column landing where column-major puts
it, empty and unknown handles, the reported support matching the extension string), 3 in
`tests/static_batch.rs` (batch identical to 5 separate draws, 50 → 1 mesh, empty batch
rejected), 5 in `tests/upscale.rs` (visible frame at 1.0/0.75/0.5/0.25, window-sized
output, no GL error, target released), 11 unit tests in `mesh/static_batch.rs`, 5 in
`render3d/instanced.rs`, 5 in `render3d/upscale.rs`, 5 in `context/instancing.rs`, and
`benches/meshes_3d.rs`.

## ADR-045 — Compile for the named core, keep `unwind`, and gate performance on counters rather than clocks

**Context.** Phase 18 asks for ARM64 compile flags, a benchmark suite, a performance CI
and a C ABI v3. Three of its four parts have a decision in them that outlives the phase,
and two of the plan's own suggestions turned out to be unusable as written.

1. **`target-cpu=native` and `+lse` are both wrong here, for different reasons.**
   `native` cannot work in a cross build — cargo runs the compiler on the host, so
   "native" would describe the development machine. And the plan's suggested
   `+lse,+crc,+crypto` includes a feature the console's CPU does not have: the PX30 is a
   Cortex-A35, which is ARMv8.0-A, and LSE atomics are ARMv8.1. `/proc/cpuinfo` on the
   device lists `fp asimd evtstrm aes pmull sha1 sha2 crc32 cpuid` — no `atomics`. The
   first `Arc::clone` of the first frame would be an illegal instruction.
2. **`panic = "abort"` cannot be applied.** `docs/C_ABI_CONTRACT.md` guarantees that no
   Rust panic crosses the C boundary; every exported function is wrapped in
   `catch_unwind` and reports `GIOCHI_ERROR_INTERNAL`. `abort` would remove the ability
   to catch anything, converting a recoverable bug into a process kill in a host game.
3. **A wall-clock CI gate lies on shared runners.** The suite has to run on
   `ubuntu-latest`, where a 10 % frame-time threshold is inside the noise of a noisy
   neighbour and the honest outcome is a flaky red X that people learn to re-run.

**Decision.**

- **Name the core, derive the features from the device.** `cortex-a35` is the default and
  is written in both `.cargo/config.toml` and `scripts/build-aarch64.sh`, because cargo
  ignores the config file's `rustflags` whenever `RUSTFLAGS` is set and the cross-build
  script sets it. `GIOCHI_TARGET_CPU` overrides the core for other boards; an unknown
  core gets **no** target features, since a wrong `+feature` is a `SIGILL` on an
  unattended device and a missing one is only slower. **`+lse` is never added**; the
  reason is written at both sites. The feature list is checked against
  `/proc/cpuinfo`, not against a datasheet.
- **`[profile.release]`: `lto = "fat"`, `codegen-units = 1`, `opt-level = 3`,
  `strip = "symbols"`, and `panic = "unwind"` (the default, deliberately kept).**
  `[profile.bench]` matches on `lto`/`opt-level`/`codegen-units` but keeps
  `debug = true`: a profiler has to be able to resolve the frames, and a stripped
  benchmark measures a binary nobody ships.
- **The blocking CI gate asserts counts, not clocks.** `tests/perf_regression.rs` uses a
  wrapping global allocator and the existing draw-call counters, so its assertions are
  identical on every machine: **0 allocations** per steady-state frame (empty and
  512 batched sprites), and exactly `ceil(sprites / max_sprites)` draw calls for 5000
  atlas sprites. Time is used only for a 16.67 ms empty-frame sanity ceiling, 66x above
  the measured value. The wall-clock comparison against `main` exists too
  (`.github/workflows/perf.yml` builds both and runs `scripts/perf-compare.py` at a 10 %
  threshold), but both sides are measured minutes apart on the same runner, which is the
  only arrangement in which a percentage means anything.
- **C ABI v3 is additive.** `GiochiFrameStats` is a hand-written *projection* of the Rust
  `FrameStats`, not the type itself, with an explicit `From` so that a new Rust field is
  a compile error until someone decides whether it belongs in the ABI.
  `giochi_engine_frame_stats` writes into caller-owned memory and returns a status code,
  following the `giochi_asset_size` precedent. `GIOCHI_ABI_VERSION` moves 2 → 3; a
  consumer written against 1 or 2 keeps working, which is why the contract asks callers
  to test `>= 1` rather than `==`.

**Consequences.**

- The console payload is 24 % (x86_64 `mini_fps`) to 32 % (`profiler_demo`) smaller, at
  unchanged speed — measured, not assumed. Stripping is 25.3 % of the ARM64 win and
  LTO/codegen the other 8.7 %; the phase changed no number that a frame-time reader would
  notice, and `docs/PERF_LOG.md` says so instead of implying a speedup.
- `strip = "symbols"` does not break the C ABI: `.symtab` goes, `.dynsym` stays, and all
  74 `giochi_*` exports remain resolvable. This was checked rather than assumed, because
  a stripped `cdylib` is exactly the kind of thing that fails only in the consumer.
- Keeping `unwind` costs about 5 % of the release payload, per the plan's own note. That
  is the price of the panic guarantee, and it is the right trade for an embeddable
  engine.
- `.cargo/config.toml` is now a place where a flag can be silently inert. The build
  script reproduces the flags, and the way to confirm what the compiler was told is
  documented in `docs/CROSS_COMPILE.md`.
- The regression gate found a real per-frame allocation on its first run
  (`SpriteBatch::flush_runs` collecting a `Vec` every flush, since phase 16). It is fixed
  by returning an iterator; the gate's baseline is now 0.

**Why not gate on frame time.** Because the number that matters is not reproducible on
the machine the gate runs on. A CPU-time gate on a shared runner measures the runner.
Counters and allocation counts do not: they are properties of the code, and they catch
the same changes — extra per-frame work, lost batching — earlier and with certainty.

**Verified by.** `tests/perf_regression.rs` (allocations, draw calls, empty-frame
ceiling; run in CI with and without `profiling`), `scripts/perf-compare.py` (self-compare
0 %, a synthetic +50 % caught, a −30 % reported), `c_smoke.c` and `python_smoke.py`
(`GiochiFrameStats` size/offset `_Static_assert`, NULL argument, zeroed reserved words),
`c_smoke_3d.c` and `python_smoke_3d.py` unchanged except for `>= 2`, the four
`scripts/ffi-smoke.sh` consumers passing on ABI 3, a `RUSTC_WRAPPER` probe confirming
`target-cpu=cortex-a35` reaches the compiler, and a SIGILL-free run of the resulting
binary on the PX30.

## ADR-046 — The MSRV is per crate: 1.86 for the engine, 1.88 for the Lua binding

**Context.** ADR-033 measured the floor with `cargo +1.75/1.79/1.82` and published
**1.82** for `mlua` 0.10. The workspace has since moved to `mlua` 0.12.2, and nobody
re-probed — the comment in `Cargo.toml` still said "probe again when you bump one".

Building on Alpine 3.21 (cargo 1.83.0) failed before compiling a single crate:

```
error: failed to parse manifest at .../mlua-sys-0.13.0/Cargo.toml
Caused by: feature `edition2024` is required
```

`mlua-sys`'s manifest is edition-2024, so a cargo older than 1.85 cannot even parse it.
Reading each dependency's `rust-version` out of the registry puts the real requirement
higher still: `mlua` and `mlua-sys` declare **1.88**, `criterion` 0.8 declares 1.86,
`glam` 0.34 declares 1.85.

The obvious fix — set the workspace to 1.88 — was wrong for a reason that only appeared
on the next try. Alpine 3.22, the current stable, ships **rustc 1.87**: one release short.
Declaring 1.88 everywhere would tell an Alpine user that the engine is unsupported when
only the Lua binding is. `[workspace.package] rust-version` is a *default*, not a ceiling:
a crate may declare its own.

**Decision.** Floors, each measured rather than inferred:

| Crates | Floor | Constraint |
| --- | --- | --- |
| `giochi-engine`, `giochi-engine-3d`, `giochi-net` | **1.86** | `criterion` 0.8 (dev-dependency) declares 1.86; `glam` 0.34 needs 1.85 |
| `giochi-engine-capi` | **1.90** | Amendment 2026-12-13: enables `physics-2d`, and Rapier 0.36's dependencies drifted — `nalgebra` 0.35 declares 1.89, `ordered-float` 5.5.1 declares 1.90 |
| `giochi-racer` | **1.90** | Amendment 2026-12-13: same physics chain, `physics-3d` |
| `giochi-engine-lua`, `giochi-demo`, `giochi-editor` | **1.88** | `mlua` 0.12 / `mlua-sys` 0.13 declare 1.88; `egui` 0.33.3 declares 1.88 |

**Amendment 2026-12-13 — the floors had silently become false.** Nothing verified the
MSRV: every CI runner uses `stable`, so a dependency that raised the real floor could not
fail anything. When `scripts/check-msrv.sh` was added and run for the first time, three
crates failed their own declared floor:

```text
giochi-editor     @ 1.88 -> notify@9.0.0 requires rustc 1.91
giochi-engine-capi@ 1.86 -> nalgebra@0.35.0 requires rustc 1.89, ordered-float@5.5.1 requires 1.90
giochi-racer      @ 1.88 -> the same physics chain
```

Fixes: `notify` pinned to `=8.2.1` (declares 1.85; 8.2.2 declares 1.88 and 9.0.0 declares
1.91, which is what a dependabot bump had introduced), `notify-types` locked at 2.1.0, and
the two physics crates declare 1.90. `giochi-engine` and `giochi-engine-3d` keep 1.86
because physics is not in their default feature set — the gate checks
`giochi-engine --features hot_reload` at 1.86 and `--features devtools` at 1.88 to hold
those promises separately, since one `rust-version` field cannot express both.

Verified:

* `cargo +1.86.0 test -p giochi-engine -p giochi-engine-3d -p giochi-engine-capi
  -p giochi-net` → all suites pass (213 + 10 + integration tests);
* `cargo +1.87.0 check -p giochi-engine-lua` → `mlua-sys@0.13.0 requires rustc 1.88`;
* `cargo +1.88.0 check --workspace --all-targets` → ok;
* on Alpine 3.22 (rustc 1.87, musl) the four core crates build, so a distribution whose
  packaged Rust is a release behind can still package the engine and the C ABI.

`clippy.toml` deliberately has **no** `msrv` key: clippy reads each crate's own
`rust-version`, so a suggestion that needs 1.87 is blocked in the four core crates and
allowed in the Lua binding. A single value there would be wrong for one of them — and
clippy emits a warning when it disagrees with `Cargo.toml`.

**A trap this walked into.** Clippy's `chunks_exact_to_as_chunks` fired across the
workspace and the first response was to convert the call sites. `slice::as_chunks`
stabilised in **1.88**, so obeying the lint silently raised the floor of every crate it
touched — caught immediately by the 1.86 build (`E0658: use of unstable library feature
'slice_as_chunks'`). The conversions were reverted; with no `msrv` in `clippy.toml`, the
lint now correctly stays quiet in the 1.86 crates and correctly fires in `giochi-demo`,
which is the one place where `as_chunks` is legitimate.

**Why not pin `mlua` back to keep 1.82.** Same reasoning as ADR-033: a lower number that
no longer builds is worse than a higher number that does. Pinning the reference binding to
an older release to protect a cosmetic claim trades a real capability for a number.

**Consequences.** A consumer that only needs the C ABI — the case the whole "C-shaped
Rust" design exists for — is no longer tied to the Lua binding's toolchain. Anyone on
1.86–1.87 gets a working engine and cargo's clear "requires rustc 1.88" for the optional
Lua crate. Anyone below 1.86 gets one clear message instead of a manifest parse error
inside a dependency.

## ADR-047 — Hot reload dispatches on the main thread; the watcher only forwards

**Context.** `notify` 6 reports changes from its own thread, and every useful reaction to a
change needs `&mut RenderContext` (or `&mut RenderContext3D`): textures, shaders and meshes
are `Rc`-owned by registries that are not `Sync`, and SDL's canvas is not `Send`. Phase 19's
plan described `watch(paths, cb)` with a callback, which reads as "call the callback from
the watch thread". That cannot compile without `unsafe impl Send` on half the engine, and
would be a data race even then.

**Decision.** Three layers, each independently useful:

1. `FileWatcher` — the `notify` backend, a `mpsc` channel, and a debounce that coalesces
   per path. Its callback does nothing but `send`. `poll()` drains on the caller's thread.
2. `AssetReloadRegistry` — which extensions reload and in what order.
3. `HotReloader` — the two together; `Engine::run_frame` calls `poll_hot_reload()` once per
   frame, **before** `update`, so the scene sees the reloaded asset in the same frame.

The debounce is measured from the *last* event for a path (150 ms), so an editor's
write/chmod/rename burst becomes one reload. `Delete`+`Create` inside a window is reported
as `Modified`, which is what a save actually is.

**A defect this exposed.** `notify` resolves the path it watches, so events arrive absolute
while the caller usually passed a relative path. The first implementation filtered events
against the relative string, which matched nothing: the watcher started, reported zero
events, and looked healthy — the worst failure mode for a developer tool. `watch_files`/
`watch_dirs` canonicalise on install, and the texture reload compares canonicalised paths
(`same_file`) because game code keeps the relative string. Two regression tests pin it.

**Consequences.** Reload latency is debounce + one frame (~166 ms at 60 fps), inside phase
19's 200 ms budget. A host that owns its own loop can use `HotReloader` directly without
`Engine`. Phase 24's `giochi_hot_reload_*` will drive this same object, not a second one.

## ADR-048 — `EngineConfig` does not grow a `hot_reload` field until ABI v4

**Context.** Phase 19's plan asks for `EngineConfig { hot_reload: bool }`. `EngineConfig` is
`#[repr(C)]`, 112 bytes, with `_reserved: [u32; 8]` documented as "must be zero", and
`tests/abi_layout.rs` locks that size. R3 forbids changing the C ABI before phase 24, and
"reuse a reserved word" would break the contract's own promise to a C caller.

**Decision.** Hot reload is configured by `HotReloadConfig` passed to
`Engine::enable_hot_reload_with`, or by `HotReloadConfig::from_env()`. `EngineConfig` is
untouched through phase 23. Phase 24c, which bumps `GIOCHI_ABI_VERSION` to 4 and is allowed
to extend the struct, adds the flag and consumes one reserved word — documented there.

The same reasoning applies to every other new type in phases 19–23: `#[repr(C)]` with
`_reserved: [u32; N]` so the v4 header can expose it without a second layout, but nothing is
*exported* to C before phase 24.

## ADR-049 — Hot reload costs nothing when the feature is off, and a `bool` when it is idle

**Context.** R2 requires that `cargo build --release` without features produce the phase 18
binary, and that overhead while disabled stay under 5%.

**Decision.** Every new module is behind a feature (`hot_reload`, and later `devtools`,
`physics-2d`, `physics-3d`). Behind the feature, `Engine::hot_reload` is an `Option` that
stays `None` unless the game asks, so an idle-but-compiled engine pays one `Option` check
per frame. `HotReloader::poll` returns immediately when `enabled` is false, and
`enabled` defaults to `cfg!(debug_assertions)` — a release build with the feature compiled
in still does nothing until asked.

Uniform capture for shader reload follows the same rule: `Program::set_capture` is off for
the built-in shaders (the per-draw hot path) and on only for shaders loaded from files,
which are the ones that reload.

**Consequences.** `cargo build -p giochi-engine --release` without features was compared
against the pre-phase binary by size; see `docs/PERF_LOG.md`, "After Phase 19".

## ADR-050 — A Lua script reloads by restarting the VM, not by patching it

**Context.** Phase 19 asks for `.lua` reload and permits the simpler option: "se complexo,
só reinicia, documentar". Globals cannot be carried across a reload without a serialisation
format, and there is no supported way to replace a running chunk's body.

**Decision.** A `.lua` change is a *program* change. The watcher lives in
`giochi-engine-lua` (it is the crate that knows what to do with a script), the scene polls
it in `transition`, and stopping the loop records `request_script_reload()`. The host reads
`take_reload_request()` after `app:run` and restarts with a fresh VM. Script globals do not
survive; a script that needs state across a reload writes it to a file.

The generation counter is `giochi_engine::hot_reload::script_epoch()`, so a host that also
enables the engine's own hot reload sees one number, not two.

**Consequences.** `giochi-demo lua <script>` restarts the script when it is saved (with the
`hot_reload` feature). Deleting a script does **not** restart — there is nothing to run —
and the generation is deliberately not advanced in that case.

> **ADR-051 is a gap in the log, recorded here so nobody hunts for a lost decision.** The
> sequence goes 050 → 052, no file in the repository cites ADR-051, and resequencing 052–079
> would rewrite every code comment that names them. Nothing was deleted to create the gap: the
> number was never used.

## ADR-052 — egui 0.32 with a hand-written SDL2 backend, not `egui-sdl2`

**Context.** Phase 20's console needs a text editor inside the game, and phase 21 needs
widgets. The plan named `egui = "0.28"` and `egui-sdl2 = "0.6"`. Neither pairing exists:
no published `egui-sdl2` supports `egui` 0.28 (0.2.x requires 0.33, 0.4 requires 0.34,
0.6 requires 0.35), and every version from 0.5 up declares `rust-version = "1.92"`.
`egui-sdl2`'s default features also pull `egui_glow` and `glow 0.17`, while the 3D crate
uses `glow 0.18`: one binary would carry two GL function tables.

**Decision.** Depend on `egui` alone, at **0.32.3** — its MSRV is 1.85, *below*
`giochi-engine`'s measured 1.86 floor, so enabling the feature cannot raise it (ADR-046) —
and own the backend:

* `giochi-engine/src/ui/egui_integration.rs` turns egui's tessellated meshes into
  `sdl2::render` geometry, which is the same `SDL_RenderGeometry` call the 2D batch already
  uses (ADR-043). Textures go through the existing `TextureRegistry`, so an egui texture is
  an engine texture handle and the debug overlay's VRAM figure includes the font atlas.
* Event translation is explicit, and the *consumed* flag is what keeps a typed `w` from
  walking the player forward.

**Measured.** `tests/devtools_render.rs` renders a frame with the console closed (0 pixels
changed in the panel area), opens it (more than 200 pixels changed), runs a command through
the same path the keyboard uses, draws debug geometry, and closes it again (0 changed).
That is the whole integration proved end to end rather than "it compiled".

**Consequences.** ~400 lines the project owns instead of four dependencies, no floor
increase, one GL table per binary, and the widget facade in phase 21 can stay C-shaped
because the backend is already ours. The cost is that egui features the backend does not
implement (clipboard, IME, cursor icons, paint callbacks) are logged rather than honoured;
`docs/DEVTOOLS.md` §7 lists them.

## ADR-053 — `god`, `noclip` and `spawn` are game concepts; the console only offers the switch

**Context.** Phase 20's built-in command list mixes engine facts (`fps`, `entities`,
`time_scale`, `dump_frame_stats`) with game concepts (`god`, `noclip`, `spawn`). An engine
cannot implement the second group: "god mode" means whatever a game's damage model says,
and "spawn a cube" requires knowing what a cube is.

**Decision.** The console *toggles* and *queues*, and the game reads:

* `god`/`noclip` toggle [`DevFlags`], which the game polls every frame;
* `spawn <kind> [count]` pushes a [`SpawnRequest`], drained once by the game;
* `reload_shaders` records a request the engine (2D) or the game (3D) handles.

A game that ignores them sees a switch that does nothing, which is honest. A game can also
replace any built-in by registering the same name — `CommandRegistry::register` replaces,
deliberately.

**Consequences.** The demo drains `take_spawn` in its loop and spawns cubes; the built-in is
exercised without the engine learning what a cube is. `time_scale` is the one built-in that
touches the engine, because the engine *does* own the fixed-step accumulator: the console
writes the value, and the frame loop multiplies by it (`0.0` pauses, `MAX_TIME_SCALE = 8`).

## ADR-054 — Debug draw projects 3D primitives instead of opening a GL_LINES pass

**Context.** Phase 20 lists `draw_aabb_3d`, `draw_ray_3d` and `draw_grid_3d`, and the plan
warns that "3D debug draw needs a separate `LineRenderer` (GL_LINES), do not mix it with
triangulated meshes". That is true for the 3D renderer. It is also true that the 2D renderer
has no GL at all — it is `sdl2::render` — and that a debug view of a 2D physics world is a
3D world seen through an orthographic camera.

**Decision.** [`DebugDraw`] takes a **column-major view-projection matrix** and projects
points itself, emitting 2D segments. The same call therefore works over the 2D renderer, over
a 3D scene's overlay, and for a side-scroller's box2d debug view. A point with clip `w <= 0`
is dropped rather than divided through — a wireframe box with one vertex at infinity is worse
than no box. The demo proves the mapping: its orthographic matrix maps world pixels to screen
pixels 1:1, and the unit test checks both corners.

**Consequences.** Debug geometry costs one `SDL_RenderLine` per segment (the 2D path already
has `draw_line`), which is fine for tens to hundreds of segments and not for a thousand.
A real `GL_LINES` pass in `giochi-engine-3d` remains the right tool for a dense 3D debug view
and is listed in `IDEAS.md`; nothing here prevents adding it later, because the projection is
a pure function.

## ADR-055 — The widget API is the engine's own, not `egui`'s

**Context.** egui is immediate-mode and meant to be called directly: `ui.add(egui::Slider::new(&mut value, 0.0..=1.0))`. Exposing it that way would be less code and less
indirection. It would also put an `egui` type in a game's source, in `Scene::render_ui`, and
in phase 24's C header — where there is no Rust and no generics.

**Decision.** The engine owns a thin facade ([`ui::Button`], [`ui::Slider`], …) and a
[`Ui`] that draws them. Rules that fell out of it:

* a widget owns the value it edits, so `Ui::slider(&mut slider)` returns whether it changed
  — one line more than egui, and the same shape a C struct has (`float value;
  uint32_t changed;`);
* layouts take `&mut dyn FnMut(&mut Ui<'_>)` rather than a generic closure, because a public
  generic function is forbidden by this crate's C-shaped rules (`tests/c_shape.rs`);
* every widget sanitises its inputs (a `NaN` slider value becomes the minimum, a
  non-positive image size becomes `1x1`), because these values come from game config and a
  debug UI must not be able to panic the game.

**Consequences.** ~350 lines of facade to maintain and one extra indirection per widget.
In exchange: no `egui` type in any engine signature, phase 24 can expose the same widgets
through `giochi_ui_*`, and swapping the backend (a GL one for the 3D crate) does not change
a game's source.

## ADR-056 — Animation is the engine's own maths over `CurveValue`, and it has no feature flag

**Context.** Phase 23 had to deliver sprite animation, easing, tweens and an event-driven
state machine. Three ways to do it were on the table: a third-party animation crate (there
is no mature, no_std-friendly, MSRV-1.86 option that fits an engine that already owns its
sprite batch); a `giochi-animation` crate mirroring `giochi-engine-3d`; or a module inside
`giochi-engine` next to `particles` and `ui`. The `CurveValue` trait published with phase 22
already describes exactly what a tween needs — interpolate between two values — and is
implemented for `f32`, `Vec2` and `Color` (and `Vec3` in the 3D crate).

**Decision.** A module, `giochi_engine::animation`, with four small pieces:

* `SpriteAnimation` stores frames as source rects with individual durations, because
  spritesheets are not always uniform grids; `from_strip` is the shortcut for the common case.
  Frame advance reduces the delta modulo the cycle duration, so a 2-second stall does not
  loop a 0.1-second animation twenty times inside one `update`.
* `Tween<T>` is generic over `CurveValue` rather than over a new `Animatable` trait. A second
  interpolation trait would mean two impls per type and a conversion at every call site.
* `Easing::sample` returns `Result`: a `NaN` progress is a bug in the caller and the engine
  reports it instead of silently rendering a `NaN` transform.
* States and events are `u32` IDs owned by the game. The engine cannot know what "run" or
  "hurt" means, and a string-keyed map would allocate on construction and invite typos that
  only surface at runtime.
* `RenderContext::draw_sprite_region` is the entire renderer support: no new pass, no new
  shader, no new state. The animation draws through the camera and the existing batch, so an
  animated sprite costs what a still sprite costs.

**No feature flag**, unlike phases 19–21. `hot_reload` and `devtools` pull in `notify` and
`egui`; `particles` and `animation` pull in nothing. A feature that only removes ~600 lines
of dead-stripped arithmetic from a binary adds a matrix cell (eight more gate combinations)
and buys no dependency. Compiled code size is unchanged for callers who do not use it, which
is the property the flag would have been protecting.

**Consequences.** `animation` depends on `particles::CurveValue`. That is a data-oriented
trait, not a particle concept, and `math` would be its natural home — but moving it now would
break the phase-22 public path (`giochi_engine::particles::CurveValue`) that `docs/PARTICLES.md`
documents. The dependency direction is `animation → particles`, never the reverse, and is
recorded here so a future refactor can move the trait to `math` with a re-export.

There is **no blending** between animations and no AI layer. A `AnimationStateMachine`
answers "which state am I in"; the game maps that to a clip. Blend trees, root motion and
frame events are not implemented and are not implied by the API.

## ADR-057 — Physics lives in two crates and behind two features

**Context.** The plan described `physics/world.rs` with `PhysicsWorld2D` and
`PhysicsWorld3D` in one module, behind `physics-2d` and `physics-3d`. The repository does
not have a crate where that works: `giochi-engine` is the 2D engine and does not depend on
the 3D renderer; `giochi-engine-3d` depends on the 2D engine, not the other way round
(ADR-037). Putting `rapier3d` in the 2D crate would mean every 2D game links a 3D physics
engine it can never use.

Rapier 0.36 *declares* 1.86 — exactly the engine's floor — but its dependencies do not
honour that declaration: measured 2026-12-13, `rapier3d` resolves `nalgebra` 0.35 (1.89) and
`parry3d` resolves `ordered-float` 5.5.1 (1.90). Turning either feature on therefore raises
the floor to **1.90**, which is corrected in the ADR-046 table above; the default feature
set of both engine crates excludes physics, so their 1.86 stands.

**Decision.** Two modules, one per crate, with the same shape:

* `giochi_engine::physics` (`physics-2d`) owns `PhysicsWorld2D` and Rapier 2D.
* `giochi_engine_3d::physics` (`physics-3d`) owns `PhysicsWorld3D`, Rapier 3D and the
  kinematic character controller.

Both have the same `BodyHandle = u64` contract, the same fixed 60 Hz accumulator, the same
`BodyDesc`/`ColliderShape`/`BodyTransform` shape and the same `sync_to_transforms` /
`sync_from_transforms` pair. What differs is what the dimension demands: 2D rotations are
an angle, 3D rotations are a quaternion, and only 3D has `move_character`.

`rapier`'s own `PhysicsWorld` is wrapped rather than exposed, so its type — which changes
between releases — never appears in a signature, and both worlds are `#[repr(C)]` with
private fields, like every other engine type.

**Consequences.** A game that wants both 2D and 3D physics links two copies of Rapier
(~2 MB each, ~4 MB together). That is the price of the crate split, and it is opt-in: with
neither feature on, neither dependency is compiled. The C ABI enables `physics-2d`
unconditionally (§20 of `docs/C_ABI_CONTRACT.md`) because the header is a contract and
must not depend on the feature set of whoever built the `.so`.

Two behaviours are worth remembering because they cost time to discover:

* Rapier's `detect_collisions` (the obvious "refresh the broad phase" call) leaves the
  world in a state where the *next* `step` no longer moves a dynamic body. `raycast`
  therefore refreshes with a zero-delta `step`, which updates the same structures through
  the supported path (see `PERF_LOG.md`).
* The character controller needs the game to apply gravity. A kinematic body that is only
  pushed sideways never reaches the floor, never snaps to it and never reports `grounded`.

## ADR-058 — The character's own collider is excluded from its movement query

**Context.** `PhysicsWorld3D::move_character` wraps Rapier's `KinematicCharacterController`.
Rapier's own examples use a rigid body with **no** collider and cast a `Capsule` shape by
hand, so the query pipeline naturally excludes the thing being moved. This engine instead
attaches a real collider to the body, because the rest of the API (`attach_collider`,
`sync_to_transforms`, raycasts against the player) expects every body to have one.

**Decision.** `move_character` builds its query pipeline with
`QueryFilter::default().exclude_collider(collider)`, excluding the character's own collider.

**Consequences.** Without it, every shape cast hits the character itself and the controller
returns a translation projected onto its own surface: the walker drifts sideways, cannot
pass a doorway, and eventually leaves the world. The bug is invisible to a test that pushes
in a single constant direction — `physics_3d_demo` passed with it for exactly that reason —
so the regression test is a **distance walked** rather than a direction: ten frames of 0.05
units must sum to 0.5, with no drift on the other two axes.

A character whose collider was created some other way (a game calling `attach_collider`
after `create_character` replaces nothing) still works: the filter is optional and falls back
to the unfiltered pipeline when the body has no collider.

## ADR-059 — The 3D HUD is a GLES painter in the 3D crate, not a second egui backend crate

**Context.** Phase 21 shipped egui over `sdl2::render`. That covers every 2D scene and
nothing in the 3D one, because the 3D path deliberately does not touch `sdl2::render`
(ADR-037) — which is why "UI over 3D" was recorded as a pendency instead of being claimed.

**Decision.** `giochi-engine-3d::ui::GlesHud`, behind a `hud` feature, owns an
`egui::Context` and paints its tessellated meshes with GLES 2.0: one shader pair, one VBO,
one IBO and a `glScissor` per draw. It takes the `glow::Context`, not the whole renderer, so
a caller can drive it from any place it already has GL.

Two GLES 2.0 limits shape the implementation and are worth writing down:

* `Mesh::split_to_u16` is mandatory, not defensive. egui emits `u32` indices and a
  text-heavy HUD passes 65 535 vertices; without `OES_element_index_uint` the alternative
  is a blank overlay on exactly the consoles this project targets.
* Attribute pointers are set per chunk because GLES 2.0 has no VAOs. At HUD sizes the cost
  is not measurable, and the alternative (`OES_vertex_array_object`) is another capability
  probe for no gain.

The painter restores every state bit it changes (blend, depth test, cull, scissor) so a
caller can draw after it, and it applies `textures_delta.set` before painting and
`textures_delta.free` after, which is what `egui::FullOutput` documents.

**Consequences.** The 3D crate gains an optional `egui` dependency — the same version the
2D engine uses, so a game that links both does not get two egui majors. The HUD is
**display-only**: there is no pointer or keyboard translation. `giochi-engine`'s translation
table is `pub(crate)` and keyed on `sdl2::Event`, which the 3D examples do read; lifting it
into a shared crate is the right move when a caller needs to click something, and inventing
a second translation table now would be two things to keep in step. Until then `--hud` shows
numbers, which is what the phase-21 criterion asked for.

## ADR-060 — Every build creates the cargo `deps` directories first

**Context.** `sdl2-sys` 0.38.0 compiles SDL2 from source (the `bundled` feature, which every
crate here enables for the core library) and its build script then copies each library it
produced into the profile directory *and* into that directory's `deps/`. It assumes `deps/`
exists, and `fs::copy` into a missing directory fails with `ENOENT`, which the script reports
as a panic:

```
Failed to copy SDL2 dynamic library from .../out/lib/libSDL2_test.a
                                     to .../release/deps/libSDL2_test.a
```

The copy to the parent directory has just succeeded at that moment, so the destination in the
message is the clue: it is always the `deps/` one.

Cargo up to 1.99 created `target/<triple>/<profile>/deps/` eagerly. Cargo 1.100 stopped doing
it, so on a cold target directory — which is what a changed `Cargo.lock` or a fresh runner
produces — the build dies before compiling a single crate of this workspace. Reproduced on
cargo 1.100.0 with an empty `CARGO_TARGET_DIR`: exit 101 with the message above; creating the
directory and re-running the identical command: exit 0.

**Decision.** `scripts/create-cargo-deps-dirs.sh` creates the directories for both profiles
and both triples, honouring `CARGO_TARGET_DIR`. It runs from every entry point that builds:
`scripts/gates.sh`, `scripts/check-aarch64.sh`, `scripts/build-aarch64.sh`,
`scripts/ffi-smoke.sh`, and all four workflows. `rust-toolchain.toml` keeps tracking `stable`
— pinning an older compiler would make the symptom disappear while leaving the trap in place
for anyone on a current one — and the workflows install it with `rustup show`, so the file is
the single source of truth for the channel and the components.

**Consequences.** One definition instead of the three lines that had been copied into
`ci.yml` alone, which is exactly why the pull-request jobs passed while the release workflow
died on all four attempts. The cost is one small step and one shell script. The removal
criterion is stated in the script: when `cargo +stable build` succeeds in an empty target
directory, delete the script, its eight callers and the note in CONTRIBUTING.md.

## ADR-061 — Optional features keep egui at 0.33.3, and dependabot cannot move it

**Context.** Dependabot PR #9 asks for `egui` 0.32.3 → 0.37.0. The pin is not habit: ADR-046
says an optional feature must not raise the workspace's `rust-version`, and `devtools` is
optional. Measured from the crates.io index on 2026-11-17, per declared MSRV:

| egui | `rust_version` | Against the workspace floor of 1.88 |
|---|---|---|
| 0.32.3 (was) | 1.85 | below |
| **0.33.3 (now)** | **1.88** | exactly the floor |
| 0.34.0–0.34.3, 0.35.0 | 1.92 | **raises it** |
| 0.36.0–0.36.2, 0.37.0 | 1.95 | **raises it by 7 releases** |

So #9 as written cannot be merged without raising the minimum compiler for every consumer,
including those that never enable `devtools`. It is also not a free bump: 0.37 removes
`Context::run` and `Context::style`, moves `TopBottomPanel` and adds `phase`/`source` to
`egui::Event`, which is the six-error wall CI reported on that PR.

**Decision.** Take the newest version the floor allows and stop there: **0.33.3**. It is
source-compatible with 0.32.3 for everything this crate uses — the bump needed no code
change at all — and the MSRV is exactly 1.88, which is what `rust-version` says.

**Consequences.** The upgrade intent of #9 is served as far as the invariant permits, and the
remaining gap is a deliberate, documented refusal until the floor rises for some other
reason. When that happens, the move to 0.37 is a real migration (the six sites above) and
must be done as its own change with the MSRV bump in the same commit, not as a dependency
bot edit.

Verified on the bump: 332 `devtools` tests, 212 `giochi-engine-3d` tests plus the HUD render
tests, and the pixel-level acceptance tests for the three UI themes; `ui_demo` and
`devtools_demo` both run 120 frames with unchanged output lines.

## ADR-062 — The egui backend is a public host API; the editor does not fork it

**Context.** Phase 30 starts `giochi-editor`, and its window has egui panels drawn over an
SDL render target. The engine already owns exactly that painter: `ui::egui_integration`
implements egui's textures, clipping and `render_geometry` batching over
`RenderContext` (ADR-052 rejected `egui-sdl2` because its MSRV and `glow` version do not
fit). The module was `pub(crate)`, so a separate crate could not reach it.

The alternatives were:

| Option | Cost |
|---|---|
| Duplicate the painter in `giochi-editor` | ~400 lines of texture bookkeeping and clip-rect handling copied out of the engine, with two implementations to keep correct |
| Build the editor inside `giochi-engine` behind a feature | the editor stops being a crate; a game pays for editor code it never uses |
| Publish the existing backend | two `pub(crate)` keywords and a `Default` impl |

**Decision.** Publish it: `giochi_engine::ui::{EguiBackend, translate_event}`, plus
`RenderContext::set_resizable` (the window has to answer to the window manager, and an
editor is the only caller that wants that). Nothing about the engine's own loop changes;
the engine keeps its single backend in `Engine` and the editor owns its own.

Making a type public is a compatibility surface: `EguiBackend` is now documented as
host-facing, its `run`/`paint` order is a contract (`textures_delta.set` before painting,
`free` after), and changing either is a breaking change for the editor.

**Why not the other two.** Duplication was rejected because the engine's backend is
already pixel-tested (`ui_render`, `devtools_render`, the three theme acceptances); a copy
would pass those tests while the editor's copy rotted. Putting the editor in the engine was
rejected by the plan's structure (R1/R2) and by the engine's own layering rule: an editor is
a consumer, not a subsystem a game links.

**Consequences.** R2 ("the editor consumes the engine, it does not modify it") is honoured
in substance: the engine gained no editor concept, only visibility on a type it already
had, and `set_resizable`, which is generic window functionality. The editor's loop, state,
theme, layout and — from phase 31 — viewport renderer live entirely in `giochi-editor`.
`tests/c_shape.rs` and the C ABI are unaffected: neither type crosses the FFI, which the
doc comments state.

Verified with the phase-30 acceptance: `cargo run -p giochi-editor -- --frames 120` opens
a 1600×900 window, the menu bar and four panels draw, `View` hides the side panels and the
viewport grows, and `SDL_VIDEODRIVER=dummy cargo test -p giochi-editor` renders three
frames headlessly.

## ADR-063 — The scene format lives in the 3D crate and is JSON with a version

**Context.** The Salto B plan required a serialisable level format in its phase 27 and told
the editor to consume it. The repository did not have one: phases 25–29 here were the 0.5.x
release work, not the plan's Production Pack (recorded in `PROGRESS.md`). Phase 31 is the
first phase that needs to *open* a scene, so the gap had to be filled before it, not
worked around inside the editor.

**Decision.** `giochi_engine_3d::scene`, compiled in unconditionally:

- `Scene { format, version, name, next_id, nodes }`, one flat node list, parents by id;
- nodes are `#[repr(C)]`-free data (`[f32; N]` arrays) with `serde` derive, so the file
  never inherits the engine's `_reserved` tails and does not need `serde` on `glam`;
- `SCENE_FORMAT_VERSION = 1`; `from_json` **refuses** a newer file (`UnsupportedVersion`)
  instead of guessing, and `migrate` is the single place a version 2 step will live;
- `next_id` is persisted and only grows, so ids are never reused after a delete — the
  undo stack (phase 37) and the selection (phase 32) store ids;
- `deny_unknown_fields` everywhere: a mistyped field is an error, not a silent default;
- `validate()` separates fatal invariants (duplicate id, missing parent, cycle) from
  warnings (duplicate name, `next_id` that would reuse an id);
- `save_to_path` writes `*.scene.tmp` and renames, so a crash mid-save cannot destroy the
  previous good file.

**Why the 3D crate.** The consumer that matters is `giochi-racer`: it boots from a `.scene`
without the editor installed. A format owned by the editor would make the game depend on
the editor's crate and its egui/SDL stack, which is the opposite of the plan's structure
(R2) and of ADR-037 (3D owns the 3D types). `serde` + `serde_json` are pure Rust, add no
`unsafe`, and do not raise the 1.86 floor.

**Consequences.** The editor has no scene model of its own: `EditorState` holds a
`giochi_engine_3d::scene::Scene`, and its `EntityId` *is* `SceneNodeId`. Editor-only
metadata (viewport camera, selection) stays out of the file until phase 38 adds the
sidecar the plan asks for. Tested with 22 unit tests: round trips through JSON and through
a file, hierarchy and subtree removal, id reuse, cycle/missing-parent detection, newer-file
refusal, foreign-file refusal, unknown-field rejection, `next_id` growth, and the bounds the
editor frames with.

## ADR-064 — The viewport is a projected wireframe; the file dialog is egui, not `rfd`

**Context.** Phase 31's plan asks the viewport to render the scene and warns that "3D
inside egui requires render-to-texture; `egui-sdl2` + FBO + GLES 2.0 has quirks", offering
the fallback "viewport occupies the whole window, panels as overlay". It also lists `rfd`
for file dialogs.

Two facts decide this repository's answer:

1. The editor paints with `sdl2::render` (2D engine). `giochi-engine-3d` creates its own GL
   context on the same window. SDL's renderer does not expose its GL context, so sharing
   one means either an unsupported state swap or a second hidden window plus
   `glReadPixels` into a texture every frame — on Mali-G31-class drivers, the exact place
   where the plan says this breaks.
2. The console target (GIOCHI-OS) has no `xdg-desktop-portal`, no session D-Bus and no GTK.
   `rfd`'s Linux backends therefore do not work where the editor is supposed to run.

**Decision.**

- The viewport projects world geometry with its own `OrbitCamera` and submits **lines** to
  the same 2D renderer the panels use — the technique the engine's `DebugDraw::draw_aabb_3d`
  and `draw_grid_3d` already ship (phase 20), which the plan itself suggested for the grid.
  Lines are clipped (Liang–Barsky) to the viewport rectangle and drawn **before** egui, so
  they cannot land on a panel. The camera is a separate value from the scene's camera node.
- Materials and lighting are **not** rendered in the editor. The editor shows where things
  are; the game window shows how they look. Phase 40 may add an FBO-based shaded preview as
  polish, and would then replace `viewport::draw` behind the same signature.
- The file dialog is drawn with egui (`editor::dialog`), listing `.scene` files, with `Up`
  and `Refresh`. It works on KMSDRM because it uses the context the editor already has.
- The frame can be read back for tests: `RenderContext::read_pixels_rgba`. SDL's packed
  32-bit conversions proved unreliable on the software renderer (measured: asking for
  `RGBA8888` returned the bytes rotated), so the helper reads `RGB24` and expands it, and
  the doc comment records the measurement.

**Consequences.** No new native dependency, no second window, no GL context juggling, and
the editor's acceptance is testable by pixels (`tests/viewport_render.rs` asserts the grid,
all three axis colours, the selection outline and that **nothing** is drawn outside the
viewport rectangle). The cost is that the editor does not preview materials; that is stated
in the user guide rather than left as a surprise, and it is the one piece of phase 31's
plan deliberately traded away.

## ADR-065 — A project is a folder with `project.toml`; assets are imported, never linked

**Context.** Phase 34 asks for a project manager, an asset browser over `<project>/assets/`,
an importer and drag-and-drop. The alternative — keep opening arbitrary `.scene` files and
let each one reference assets by whatever path it was written with — works for one demo and
fails as soon as a second machine, or the console, tries to load it.

**Decision.**

- A project is a directory with `project.toml`:
  ```toml
  name = "my-project"
  scenes = ["scenes/default.scene"]
  ```
  `Project::create` makes `assets/` and `scenes/`, `Project::open` validates, and
  `validate()` reports missing scenes and missing folders as **warnings** — a project with
  a stale listing still opens, because refusing would hide the assets that are fine.
- Scenes and asset references are stored **relative to the project root**, with `/`
  separators. `Project::relative_to_root` keeps a path outside the root as given instead of
  inventing a `..` chain.
- Saving a scene into the project runs `register_scene` and rewrites `project.toml`; that
  file is the list a game or the user reads to find the scenes.
- **Import copies**, into `assets/<kind>/`, with `name-1.ext` on a collision. Linking would
  make a project depend on where the user happened to have the file; copying makes it
  self-contained, which is the whole point of a project folder. Re-importing the same file
  cannot overwrite a copy a scene already points at.
- The browser's listing is a **snapshot**: scanned when a project opens, after an import, or
  on **Refresh**. A per-frame `read_dir` over an asset folder on a handheld SD card is a
  stutter waiting to happen.
- **glTF is recognised, not loadable.** `.gltf`/`.glb` appear under Models and are marked
  `(no loader)`, and dropping one reports by name that the loader belongs to the pending
  Production Pack (ADR-063) and that `.obj` is what works. Hiding them would look like a
  failed import; doing nothing would be worse than saying so.
  *Superseded by ADR-073*: the loader exists since phase 26.6, the `(no loader)` marker is
  gone, and a glTF instantiates like an OBJ. What survives from this bullet is the principle:
  a format the loader cannot read is refused **by name**, never hidden.
- `toml` 0.8 (MSRV 1.65) is the only new dependency, and it reuses the `serde` derive the
  scene format already has.

**Consequences.** The editor now has one place that knows where files live, which is what
phases 38 (projects, recent files, autosave), 40 (packaging) and 41–45 (the racer's
`assets/tracks/`) all need. The cost is that a scene edited outside a project stores paths
that only work relative to wherever it was saved — true before this phase too, now stated.
Verified by `tests/project_flow.rs` (create → import → save → reopen, missing scene warning,
import without project, dialogs' start directory) and by
`cargo run -p giochi-editor --example editor_project_demo`, which prints `project=ok`.

---

## ADR-066 — A gizmo drag recovers the target transform every frame from the state it started in

**Context.** Phase 35a adds translate and rotate handles. The obvious implementation applies
each frame's pointer delta to the node's current transform: simple, and wrong in three ways.
The error accumulates, so a slow drag and a fast one end somewhere different; a drag that
crosses the axis and comes back does not return to where it started; and phase 37 has to undo
one *drag*, which needs the transform from before the drag — recoverable from per-frame deltas
only by replaying them.

**Decision.**

- `Drag` stores the node, the handle, the **start** `NodeTransform`, the frozen
  `GizmoGeometry`, the parent's `ParentSpace`, and a `DragKind` holding the grab parameter
  (the axis parameter or the ring angle at the press).
- Every frame `Drag::transform_for(ray)` recomputes the transform **from `start`**: the
  distance travelled along the axis, or the angle swept on the ring. Nothing accumulates, so
  a drag out and back lands exactly on the original value, and the value does not depend on
  the frame rate.
- Rotation unwraps: `unwrap(raw, previous)` picks the 2π branch nearest the last angle, so
  crossing ±π does not spin the object by 360°.
- The geometry is **frozen** at press time. If the handles were recomputed per frame they
  would follow the node, and the arrow would crawl away from under the pointer.
- A drag applies the offset in the **parent's** space when the node has a parent, so a child
  of a rotated object moves along the arrow the user sees, not along its own local axes.
- One drag commits **one** modification: `dirty` is set and the status line is written when
  the button is released, not on every frame. The `start` transform is what phase 37's
  `CommandStack` will push, which is why it is kept in the `Drag`.
- While a drag is alive the pointer never selects: the press that grabbed the arrow would
  otherwise also pick the node behind it.
- Pointer position and release are read from SDL even when the pointer has left the viewport
  rectangle, so dragging past the edge keeps working instead of sticking. Only the *start* of
  a gesture requires the pointer to be inside.

**Consequences.** Phase 35b's scale gizmo is the same shape with one more `DragKind`, and
phase 37 gets its undo unit for free. The cost is one `NodeTransform` copy per drag and a
`transform_for` call per frame — nothing measurable next to the per-frame wireframe pass.
Verified by the `giochi-editor` unit tests (axis parameter recovery, parent space with a
rotated parent, wrapping near ±π, a release ending the drag) and by the pixel test
`the_gizmo_reaches_the_framebuffer`, which asserts the handles actually reach the canvas.

---

## ADR-067 — The scale gizmo follows the node's own axes and measures from the grab, not from the centre

**Context.** Phase 35b adds scale. Two questions had to be answered that translate and
rotate do not ask.

1. **Which axes?** Translation is meaningful in world axes (moving something north is moving
   it north) and rotation in world axes is the familiar convention. Scale is not: it is a
   property of the node's own frame. A node rotated 45° has `scale.x` along an axis that is
   nowhere near the world X, and a handle drawn along world X would stretch a different
   dimension from the one it points at.
2. **Ratio of what?** Scale is a factor, and a factor needs a reference. Dividing the
   pointer's current distance by the distance at the grab is the obvious choice, and it
   explodes when the pointer is grabbed near the centre — a grab two points from the pivot
   turns a one-pixel move into a factor of three.

**Decision.**

- `GizmoGeometry` gained a `rotation`, identity by default. The translate and rotate gizmos
  build it with `for_camera` and stay in world axes; the scale gizmo uses
  `with_rotation(node.world_rotation)` and every handle points along a node axis. Handle
  directions are read through `axis_dir`, never through `GizmoHandle::axis`.
- The axis factor is **additive from the grab**: `1 + (current − start) / handle_length`.
  Grabbing anywhere on the handle and dragging one handle-length outward doubles the scale;
  it does not matter where along the handle the grab was. No division by the grab distance,
  so no singularity at the pivot.
- The uniform (centre cube) factor measures the pointer's offset from the centre in the
  **camera's screen plane**, rebuilt from the ray itself (`screen_offset`), so the function
  stays pure and testable with a hand-built ray. It is measured along the direction the drag
  *started* in, so dragging back through the centre shrinks past 1× instead of growing again.
- The centre cube is grabbed *at* the centre, where that direction is float noise. Below
  `CENTER_POINTS` of offset the direction falls back to screen-right, which is the only
  choice a user can predict.
- **No mirroring by drag**: the factor is clamped to `MIN_FACTOR = 0.01`. A negative scale
  component written in the inspector is preserved by a uniform drag (it multiplies), but a
  drag cannot create one — an object flipping inside out with no warning is a trap, and
  nothing in the plan asks for mirroring.
- The tool change (`Q`/`W`/`E`/`R` or the toolbar) **cancels any drag in progress**: a drag
  is only meaningful for the tool that started it, and a translate grab finished as a scale
  would apply a factor computed from a parameter along the wrong handle.
- The selected object also gets a **dashed AABB** while a tool is armed
  (`gizmos/outline.rs`), because the solid box every object carries stops answering "which
  one will change" once the scene has more than one object. Dashes are drawn as alternate
  segments of a fixed fourteen per edge: the renderer has no line style, and a fixed count
  per edge keeps a 1 cm box from reading as a solid line.

**Consequences.** Scale now behaves like every other 3D package for the two things users
notice — the handle points at the dimension it changes, and the drag does not care where it
grabbed. The cost is one `Quat` per geometry and a `Vec2` in `DragKind::ScaleUniform`.
Verified by `gizmos::scale` unit tests (linear factor, the clamp, one component at a time,
negative components preserved, rotated geometry pointing at node axes, centre-first picking),
the drag tests in `lib.rs` (per-axis and uniform, position untouched) and the pixel test
`the_scale_gizmo_and_the_selection_box_reach_the_framebuffer`.

---

## ADR-068 — Node editing is a set of scene functions, and a reparent keeps the local numbers

**Context.** Phase 36 adds create, delete, duplicate and reparent. Two of those are the kind
of operation that looks trivial and is not: a duplicate that reuses an id overwrites a node
without any error, and a reparent that allows a cycle produces a scene the editor can render
(because the tree walk stops at the visited set) but the format refuses to load. Both fail
silently, days after the mistake.

**Decision.**

- The four operations live in `editor/node_edit.rs` as **functions of `&mut Scene`**, not
  methods on `EditorState`. `EditorState` wraps them only to select the result and set the
  status line. The rules are therefore testable without a renderer, a window or an egui
  context, which is where every rule below is actually checked.
- **Names are made unique** (`Cube`, `Cube 2`, …). The format allows duplicates and only
  warns; two identical rows in the hierarchy are indistinguishable to the person clicking
  them.
- **Duplicates copy the whole subtree**, with fresh ids and the internal parent links
  preserved, inserted as a *sibling* of the original and offset by one unit in X and Z.
  Copying one node of a wheeled car produces two objects that look broken together. A
  selection that contains both a parent and its child duplicates only the parent: doing both
  would produce the child twice.
- **Ids are never reused.** `delete` removes the subtree; `Scene::add_node` takes
  `next_id`, which only grows. A scene file that referenced the deleted id now references
  nothing, which is the honest outcome.
- **Reparent keeps the local transform.** The node's numbers are its own; moving it under a
  parent that has a transform makes it move *with* the parent, which is what a child is. The
  alternative — preserving the world position by rewriting the local numbers — silently
  rewrites the data the user typed into the inspector.
- **Reparent refuses cycles** (into itself, into its own descendant) with an error the
  status bar shows, and the hierarchy panel greys the row before the drop is attempted by
  checking the snapshot. The panel's check is an affordance; the scene's check is the
  guarantee.
- Duplicating and deleting are per-node actions **from the row that was right-clicked**, not
  from the whole selection: the menu said "Delete" next to *this* row. The keyboard shortcuts
  act on the selection, which is what a shortcut means.
- `editor/tests/node_editing.rs` is the acceptance: build a tree, edit it, save it, reload it
  and check `validate()` reports nothing. Everything the editor can build has to be a scene
  the format accepts.

**Consequences.** Phase 37 can wrap these four functions in `Command`s without touching the
rules, and the reparent/duplicate paths already have their failure modes spelled out.
Verified by 14 unit tests in `node_edit`, 8 in `EditorState`/`hierarchy` and 4 integration
tests in `tests/node_editing.rs` (save/reload round trip, ids not reused, duplicate
independence, every kind created and deleted).

---

## ADR-069 — Commands carry before and after, and a continuous gesture merges into one entry

**Context.** Rule 6 of the plan: undo/redo is universal from phase 37, and one whole drag is
one command, not one per frame. Two things make that harder than it sounds. The inspector
applies its edits immediately, and a `DragValue` reports a change on *every frame* of a drag.
The gizmo code, by contrast, already recomputes from the state a drag started in (ADR-066),
so it naturally has one pair of nodes at the end.

**Decision.**

- `trait Command { label, apply, undo, as_any, as_any_mut }`, and a `CommandStack` holding
  two `Vec<Box<dyn Command>>`. `push` applies the command, appends it to the undo side and
  **clears the redo side**: after an undo, the first new edit is a new future, which is what
  every editor does and what a two-list stack can express.
- Commands carry **whole nodes**, not deltas: `SetNode` holds `before` and `after`,
  `RemoveNodes` holds the removed subtrees, `AddNodes` holds the copies. A delta would need a
  schema for every field of the scene format, and every caller already has the two nodes in
  hand.
- `push_mergeable(scene, command, merge)` merges a `SetNode` into the entry already on top
  when the node and the label are the same and the caller says the gesture is continuing.
  Merging keeps the **original `before`** and replaces `after`, so undo goes back to the value
  from before the gesture began — not to the value one frame before the last one.
- The *caller* decides continuity, because only the UI knows: the inspector passes
  "pointer is down or the egui context wants keyboard input", and the gizmo passes `false`
  because its drag has already ended. Nothing in the stack looks at a clock, which is what
  keeps the tests free of sleeps.
- A finished gizmo drag pushes exactly one `SetNode`, built from the node as it now is and the
  same node with `transform` set back to `drag.start`. The scene was written every frame for
  the user to see, and the command's `apply` writes the same values again — idempotent, and
  the price of not threading a "don't apply" flag through the stack.
- Dirty tracking is a **depth marker**, not a flag: `mark_saved` records the stack depth, and
  `is_dirty` compares. Undoing back to the save point is therefore clean again, which a
  boolean cannot express. Opening or creating a scene clears the history.
- `EditorState` is no longer `Clone`: the stack owns trait objects, and a copied history would
  be a second history of the same scene. Nothing needed the copy.
- `node_edit`'s functions still perform the edit; the command wraps the result and records the
  before. `Reparent` reads the old parent first, then moves, then pushes.

**Consequences.** Phase 38 will save through the same dirty marker, and any future command
(renaming, material presets) is one struct. The cost is that a caller who edits the scene
without a command cannot be undone, which `mark_dirty`'s doc comment now says out loud.
Verified by 15 unit tests on the stack (apply/undo/redo, redo cleared by a new push, the
depth cap, merge rules, save marker), the per-command round trips, `EditorState` tests for
create/duplicate/delete/reparent undo and for undo-all being clean, and the loop tests
`a_whole_drag_is_one_undo_step` and `ctrl_z_and_ctrl_y_walk_the_history`.

---

## ADR-070 — Autosave writes a separate `.autosave` file, and quitting asks

**Context.** Phase 38: recent files, autosave, session recovery, and a "save before quitting"
prompt. Autosave is the feature most capable of destroying work while trying to protect it —
overwrite the scene every minute and a bad state gets written over a good file, silently, with
the user's own hand on the keyboard.

**Decision.**

- Autosave writes **`<scene>.scene.autosave` next to the scene**, never over it. A scene that
  has never been saved writes to `<config>/autosave/<name>.autosave`. The user's deliberate
  save is the only thing that touches the scene file.
- It fires only when the scene is **dirty** and only on the interval (60 s by default, `0`
  disables). An unchanged scene written every minute is SD-card wear for nothing, and on
  GIOCHI-OS the project lives on an SD card.
- The timer takes `now` as an argument (`tick_autosave(Instant)`) rather than reading the
  clock, so the tests advance time instead of sleeping. The first check starts the clock
  instead of firing immediately: opening a scene must not produce an autosave before the user
  has done anything.
- **Recovery is offered, never automatic.** `File > Recover autosave` is enabled only when the
  autosave is **newer than the scene file**; an older autosave describes work that has already
  been saved, and offering it invites throwing away newer data. Recovered work is marked
  dirty: the file on disk is not it.
- **Quitting with unsaved changes asks** (`Save and quit` / `Discard` / `Cancel`). The prompt
  is a modal, and `Discard` is armed on the first press and acts on the second: it is the only
  destructive action in the editor, and one misplaced click must not do it. Saving from a
  scene with no path opens the save dialog and quits once the file is written.
- **Quitting writes the settings file.** The close button, `Esc` and `File > Exit` all go
  through `request_quit`, so the prompt is not bypassable by the window manager's ✕.
- Settings live in `$XDG_CONFIG_HOME/giochi-editor/settings.toml` (or `~/.config/…`), are
  written whole (temporary file + rename), and are read as **defaults on any error**: losing
  the recent list is a nuisance, refusing to start because of it is a bug report. The recent
  list caps at ten, deduplicates by absolute path **and kind** (a scene and a project can
  share a path), and is filtered by kind in the menu.
- `--config DIR` (and `GIOCHI_EDITOR_CONFIG_DIR`) relocates all of it. The tests and CI use it
  so a test run never writes into the developer's home; `EditorState` also refuses to write a
  settings file it has never read, which is what makes a test that never calls
  `load_settings` harmless by construction.

**Consequences.** Phase 40's packaging can ship a portable build by pointing `--config` at the
memory card. Verified by 12 settings tests, 8 autosave tests (timer, newer-than-the-scene rule,
corrupt file), 6 `EditorState` tests for the quit prompt and the dirty-scene rules, and 6
integration tests in `tests/session_flow.rs` (recent list across a restart, crash → autosave →
recover, stale autosave not offered, autosave off, project in the recent list).

---

## ADR-071 — Play-in-editor opens a second, OpenGL window; the scene→renderer conversion is pure data

**Context.** Phase 39 asks for a Play button that runs the scene from inside the editor, with
Stop and the editor state intact. The obvious implementation — draw the scene into the
viewport — is the exact thing ADR-037 and ADR-064 refuse: a window cannot reliably host both
an `SDL_Renderer` and a GL context, and an FBO round trip is the fragile path those ADRs
rejected for the Mali drivers this project targets.

**Decision.**

- Play opens a **second window** built with `Window::new_opengl`, the only kind that can host a
  GL context, and renders the scene there with `RenderContext3D`. The editor's window is
  untouched and the editor loop simply waits, which is what keeps the editor state intact.
- The scene→renderer conversion lives in `play/plan.rs` as **pure data**
  (`PlayPlan { instances, light, camera, meshes, unsupported }`): no GL, no window, no
  `Platform`. The upload happens in `play/mod.rs`. This split is what makes the risky part —
  world transforms, the camera's look-at point, which node supplies the light — testable in a
  plain `#[test]` on a machine with no GPU.
- **Meshes are deduplicated by a rounded spec** (`MeshSpec`, sizes in millimetres): ten cubes
  are one upload and ten draws, and the millimetre rounding keeps the key `Eq + Hash`, which
  an `f32` size is not. Two cubes that differ in the fourth decimal are the same cube on
  screen.
- **The camera's look-at point is transformed by its node's world matrix too**, not only the
  eye. Moving a camera node without re-aiming it is the classic way to get a preview that
  stares at where the camera used to be, and the unit tests pin both ends.
- **The light comes from the first light node, turned by its world rotation.** A directional
  light has no position in the engine; the node's rotation is the only part of its transform
  that means anything.
- **A scene with no camera gets one framing the geometry.** A preview of a black screen is
  indistinguishable from a broken preview.
- **Unsupported nodes are reported, not hidden**: a `.gltf` (no loader, ADR-063) or an `.obj`
  that is not on disk lands in `PlayPlan::unsupported` and the status bar says how many. A
  silent hole in the scene reads as an editor bug.
  *Partly superseded by ADR-073*: a `.gltf` is no longer unsupported by definition — only one
  the loader refuses (Draco/meshopt) or whose file is missing. The rest of the rule stands.
- **Physics and gameplay are not here.** "Play" renders the scene as it is, with an orbit
  camera the user can drive (right-drag, wheel). Movement, physics and game logic belong to
  the game (phases 41–45), which consumes `PlayPlan` — the plan did not ask the editor to
  grow a gameplay runtime, and inventing one would be scope, not progress.
- `--play-frames N` runs the preview once at startup and returns, which is what lets the
  preview be exercised in a script and in CI; the preview window is the one thing a headless
  run cannot click.

**Consequences.** Phases 41–45 now have the piece they were missing: a scene file can be
turned into draw calls with no editor in the loop. The cost is that Play needs a driver that
can open a second window — on KMSDRM it cannot, and the editor says so in the status bar
instead of failing silently. Verified by 15 unit tests on `PlayPlan` (world transforms, shared
meshes, camera derivation with and without a node, light rotation, bounds, unsupported files),
2 on the play options, the offscreen GL test `play_render`, and a real x11 run of
`--frames 5 --play-frames 3` that reported `Played 3 frame(s)` on the actual GPU.

---

## ADR-072 — The editor ships as a folder, and its assets are found relative to the binary

**Context.** Phase 40 packages the editor, and rule 11 of the plan says the build is part of
the deliverable. Two problems surface the moment the binary leaves the checkout.

1. `IconSet::default_directory()` returned `CARGO_MANIFEST_DIR/assets/icons` — a path on the
   **build machine**. In a package it resolves to nothing, `IconSet::load` logs a warning per
   icon, and the hierarchy silently falls back to text labels. Nothing fails; the editor just
   looks worse.
2. A binary run from the repository root finds `assets/` in the current directory, so a
   packaging bug is invisible until someone copies the folder somewhere else.

**Decision.**

- **A folder, not an archive.** A package is
  `dist/giochi-editor-<version>-<target>/` containing the binary, `assets/icons/`,
  `assets/scenes/`, `README.txt`, `USER_GUIDE.md`, `VERSION` and `MANIFEST.txt`. On GIOCHI-OS
  "installing" is copying a folder to the SD card; an archive would make every bug report
  start with "did you extract it?".
- **`MANIFEST.txt` is a `sha256sum` list** of everything in the folder, written from a
  temporary file *outside* the folder being walked (a manifest that lists itself fails its own
  check — it did, on the first run).
- **Assets resolve relative to the executable**: `GIOCHI_EDITOR_ASSETS`, then
  `<exe dir>/assets/icons`, then `./assets/icons`, then the source checkout. The rule is a
  free function (`resolve_assets`) taking its candidates, so it is tested without mutating
  process-global environment variables that `cargo test` shares between threads.
- **`scripts/verify-editor-package.sh` runs the packaged binary from inside the package** and
  asserts three things a build cannot: the manifest matches the files, `--version` prints, and
  **no icon failed to load**. The last one is the only way to catch problem (1) — a missing
  icon is a warning, not an error, so "it started" proves nothing.
- `--version` exists so the packaging script names the folder from the crate's own version
  rather than from a line in a script that a release forgets to touch.
- `--config DIR` (ADR-070) is what makes a **portable** install: settings and autosaves inside
  the package, so the editor leaves nothing behind in `$HOME`.
- CI runs `scripts/package-editor.sh` and then the verifier. Packing is a gate, not a habit.

**Consequences.** The editor can be handed to someone with an SD card. The cost is that the
binary is useless without its `assets/` folder — stated in `README.txt` and checked by the
verifier rather than assumed. Verified by `scripts/verify-editor-package.sh` (manifest,
version, icons, headless run of the packaged binary from inside the package), the unit test
`the_assets_folder_next_to_the_executable_wins`, and a real `giochi-editor 0.1.0` package built
and run in this session.

---

## ADR-073 — glTF without the `import` feature, and node transforms baked into the vertices

**Context.** The Production Pack's loader (phase 41's prerequisite) is glTF/GLB. The obvious
dependency is the `gltf` crate with its default features, which include `import` — and
`import` brings in `image`, whose declared MSRV is **1.88**, above the 1.86 this crate
promises (the same class of problem as ADR-061's `egui` ceiling).

**Decision.**

- `gltf` is depended on with `default-features = false, features = ["utils"]`. `utils` is the
  accessor reader — the fiddly part (normalised integers, strided buffers, sparse accessors)
  that nobody should rewrite. `import` is not used: the buffers are loaded here, from the
  GLB binary chunk, a base64 `data:` URI, or a file resolved against **the model's own
  directory** rather than the process's working directory.
- `base64` 0.22 (MSRV 1.48) decodes `data:` URIs. That is the crate's only new dependency,
  and it is pure Rust.
- **Node transforms are baked into the vertices** at load time (`world = parent · node`),
  and normals go through the inverse-transpose of the 3×3. The renderer draws one mesh with
  one model matrix; a scene graph in the renderer is the game's job (phase 41), not the
  loader's. The consequence is stated: a glTF's node animation cannot be replayed from the
  loaded mesh.
- **One mesh per primitive**, each with its material factors. That is what makes a model
  with a painted body and emissive lights look like the file's preview, instead of one
  averaged colour.
- Materials are the **factors** only (`baseColorFactor`, `emissiveFactor`, `metallicFactor`,
  `roughnessFactor`, `doubleSided`, `alphaMode`). Textures would need a texture cache keyed
  by image, mime type and sampler — a different piece of work, and the `image` dependency
  that MSRV forbids.
- **Triangles only.** Lines, points, strips and fans are refused *by name*, and Draco/meshopt
  with them: a compressed file needs a decoder, and a message that says so is worth more
  than a model that half-loads.
- **A file with no triangle geometry is an error.** Lights, cameras and skins are legal glTF
  and are not geometry; a scene node pointing at such a file should be reported, not drawn as
  nothing.
- `MeshSource` gained a **`gltf` variant** rather than storing a glTF path in `obj`: two
  formats, two loaders, and a tool that knows one of them can tell which it is looking at.
  The scene format stays additive — an old file loads unchanged.

**Consequences.** Phase 41 can load a car. The editor's preview draws glTF scenes with their
own materials, and the "(no loader)" marker is gone from the asset browser. Verified by 13
loader unit tests (data URIs, GLB, external buffers, transforms, materials, refusals) plus a
4-test integration file — including one that loads a `.gltf` from a *different* working
directory, and one that uploads through the real renderer, draws, and asserts
`take_gl_error() == 0`.

---

## ADR-074 — PBR-lite means emissive, metalness and roughness; `roughness` and `shininess` coexist

**Context.** The Production Pack asked for a "material system with normal/emissive/roughness".
A full metallic-roughness BRDF needs image-based lighting to look like anything; on a single
directional light it is a dark grey blob. Normal maps need a tangent basis the vertex layout
does not carry.

**Decision.**

- `render3d::Material` carries `base_color`, `emissive`, `specular`, `metallic`, `roughness`,
  `shininess`, `double_sided`. The three additions are the ones a GLES 2.0 Blinn-Phong term
  can express **visibly**:
  - `emissive` is added after lighting (a tail light reads as lit, not merely bright);
  - `metallic` tints the highlight with the surface colour and removes the diffuse term (the
    difference between chrome and white plastic);
  - `roughness` converts to the Phong exponent with `2/r² − 2`, clamped to `1..=128`.
- **Both numbers exist**, and the rule between them is explicit: `roughness == 0.5` is the
  "not set" marker and lets `shininess` win; any other roughness wins. That is what lets every
  scene written before this phase look identical afterwards — a promise with its own test
  (`an_old_scene_without_the_pbr_fields_still_loads`).
- Two new uniforms (`u_emissive`, `u_metallic`) instead of a new shader: `Phong` and
  `Instanced` still share one fragment source, so an instanced cube and a plain one remain
  pixel-identical, which phase 17's A/B depends on.
- **`u_emissive` is a `vec3` and must be uploaded with `glUniform3f`.** Uploading it with
  `glUniform4f` is legal GLSL, and radeonsi answers `GL_INVALID_OPERATION`: the frame does not
  draw and the only clue is `take_gl_error()`. Both GL tests now assert the error queue is
  empty after drawing.

**Consequences.** A glTF model and a hand-written scene shade the same way, through the same
`draw_mesh_material`. Normal maps and textured roughness stay out — they need the tangent
basis and the texture cache that ADR-073 also deferred. Verified by 7 tests on `Material`
(conversion monotonicity, clamp, the marker rule) plus 4 on the scene conversion and the
round trip through JSON.

---

## ADR-075 — A\* on a grid, with corner-cutting refused and a total tie-break

**Context.** The Production Pack asked for pathfinding. A navmesh is the general answer and
brings a mesh generator, a polygon clipper and a funnel algorithm; the games this engine has
are a top-down racer, a platformer and a tile map, whose level data is already a grid.

**Decision.**

- `NavGrid` + A\* with two heuristics: **octile** when diagonals are allowed, **Manhattan**
  when they are not. Both are admissible for their movement model, so the first time the goal
  is popped the path is optimal, and both are integer (step costs 10 and 14) so there is no
  floating-point tie to be unlucky about.
- **Corner cutting is refused by default.** With diagonals allowed, a path can slip between
  two cells that touch only at a corner; a character with any width at all walks through the
  wall. `PathOptions::prevent_corner_cutting` is on, and [`NavGrid::line_of_sight`] applies the
  same rule so smoothing cannot hand back a leg the search refused.
- **The tie-break is total**: `(f, h, y, x)`. Two equal-cost routes are otherwise popped in
  whatever order the heap produces, which gives a different path on two runs of the same map.
  A replay, a test and a debugger all need the same answer twice.
- **`max_expansions` is a parameter, not a constant**: a hopeless search on a big map is
  bounded, and "no path" is something a game can show.
- `from_rows` reads a map from ASCII, which is what the tests use and what a game's collision
  layer already looks like.

**Consequences.** A racer can route an AI car around a track and a platformer can route an
enemy along a floor, with one implementation and no dependency. A navmesh would still be the
right answer for arbitrary 3D geometry; nothing here promises it. Verified by 16 tests,
including the corner-cut shape, determinism across eight runs, the expansion cap and the
"path never repeats a cell" walk over a maze.

---

## ADR-076 — Cameras: an exponential lag, a deterministic shake, and keyframes with easing

**Context.** A game needs three things the editor's orbit camera does not provide: a camera that
follows the player, one that reacts to an impact, and one that shows a scripted moment.

**Decision.**

- `FollowCamera` converges with `1 - exp(-stiffness · dt)`, the exact solution of a first-order
  lag over `dt`. A naive `position += (target - position) * 0.1` moves twice as fast at 120 fps
  as at 60; this one is frame-rate independent **and** always in `0..=1`, so it cannot
  overshoot. A spring with a badly chosen constant is the usual failure and is not reachable
  here.
- The look-at point **leads the target along its velocity** (a third of a second by default),
  which is what makes a fast car show the road ahead instead of the road behind.
- `snap` places the camera immediately, for a respawn.
- `ShakeCamera` is **trauma that decays**, mapped to an offset by `trauma²` and a hash-based
  noise with no state to seed. `trauma²` makes a small hit a small shake; the hash makes two
  runs of the same replay shake identically, which a `rand` would not without a seeded
  generator anyway. The look-at point shakes less than the eye.
- `CutsceneCamera` is keys with **per-segment easing** (`Linear`, `SmoothStep`, `EaseIn`,
  `EaseOut`). Sampling before the first key or after the last clamps instead of extrapolating,
  so a caller that runs one frame too long gets the last shot, not a camera flying into space.
- `CameraDirector` composes them: a playing cutscene wins, the shake is added on top, and the
  follow camera keeps updating during a cutscene so the return is seamless rather than a jump.
- Everything is `f32` math with no GL and no window, so the whole subsystem is tested without a
  driver.

**Consequences.** Phase 41's chase camera and phase 44's impact feedback are `CameraDirector`
calls. Verified by 18 tests: convergence without overshoot, 60-vs-240 fps agreement, the
look-ahead direction, every easing's endpoints and monotonicity, trauma clamping, decay,
determinism, cutscene interpolation and handing back to the follow camera.

---

## ADR-077 — Saves are a header the engine owns and a payload it never looks at

**Context.** "Save/load with slots" is on the Production Pack list, and it is the feature where
a bug destroys the player's progress rather than a frame.

**Decision.**

- `SaveSlots` stores a **text header** (magic, version, slot, name, timestamp, playtime,
  `payload_bytes`) followed by `---` and the game's payload, which the engine treats as an
  **opaque string**. Parsing it is the game's job; not mangling it is the engine's.
- `payload_bytes` is what makes that promise real: a payload may contain `---`, a line that
  looks like a header, or no trailing newline at all, and it still reads back byte for byte.
  There is a test whose payload is exactly those traps.
- **Atomic write**: `.tmp` + rename. On GIOCHI-OS the save folder is on an SD card, where losing
  power mid-write is not hypothetical.
- **Versioned**: a file from a newer build is refused with both numbers
  (`SaveError::Version { found, supported }`); an older one is read, which is what a version
  number is for.
- **The slot number is the only input to the file name** (`slot-N.save`), and it is range
  checked. A caller cannot hand a path in, so there is no traversal to get wrong.
- `info()` treats a damaged file as *no save* rather than as an error: a load menu with eight
  rows should draw seven and leave one empty. `load()` reports it in full.
- The header carries the display name and playtime, so a menu draws its rows without parsing
  eight payloads.
- The clock is injected in `save_at` so the tests do not depend on the time.

**Consequences.** Phase 41's championship progress and phase 45's best lap times go through one
implementation with the atomicity and the version check already right. Verified by 14 tests:
round trip, the header-looking payload, empty payload, out-of-range slots, newer/older versions,
four kinds of damage, ordering, replacement without a `.tmp` left behind, name sanitising, and
a save a human can read.

---

## ADR-078 — i18n is a `key = value` file, and a one-pass substitution

**Context.** Strings in three languages, in a crate that deliberately has no `serde`.

**Decision.**

- A catalogue is a text file of `key = value` lines; `#` starts a comment, everything after the
  first `=` is the value, and only `\n` and `\\` are escapes. A JSON parser for a flat list
  would be three times the code and would need a dependency to justify, and a value is allowed
  to contain `{`, `%` or `$` without escaping — which is exactly what translations contain.
- A line without `=` is **skipped and counted**, not fatal: a translator who leaves a paragraph
  in the file should not blank the menu.
- **One-pass substitution** of `{name}`. Repeat-until-stable turns a translation into a template
  engine and lets a bad string recurse; one pass means a value containing a placeholder stays
  literal, and there is a test for it.
- An unknown placeholder stays visible (`Lap 1 of {total}`) rather than being deleted: a missing
  value should be seen, not silently swallowed.
- Fallback chain: active language → fallback language → the key. An **empty** translation counts
  as missing, because `menu.quit =` is a mistake and showing the key is more useful than showing
  nothing.
- `Translator::missing_keys(other, reference)` is the check a shipping build runs. The shipped
  catalogues are covered by `tests/i18n_catalogues.rs`, which also compares the **placeholders**
  of every string across languages — the failure mode that otherwise ships as "Volta  of 5".
- The engine exposes `Language::is_rtl` and nothing else about direction: the engine does not
  lay out text, so it can answer the question and the game's UI code decides.

**Consequences.** A game ships `assets/i18n/*.txt` and calls `Translator::format`. Verified by
12 unit tests and 5 on the shipped catalogue.

---

## ADR-079 — Audio buses are a multiplier on the master, applied after `SDL_mixer` allocates the channel

**Context.** "Audio buses" is on the Production Pack list because a pause menu needs to stop
the engine without stopping the music, and a settings screen needs a music slider that is not
also a sound-effects slider. `SDL_mixer` has no mixer groups: it has `Mix_VolumeChunk` and
`Mix_VolumeMusic`, both a single number per channel.

**Decision.** Four buses — `Master`, `Sfx`, `Music`, `Ui` — numbered 0–3 and pinned in
`docs/C_ABI_CONTRACT.md` §5.6, because the C ABI passes them as integers. The bus is recorded
**per channel** in `AudioSystem`, and its volume is written with `Mix_Volume(channel, …)` right
after the channel exists.

- **A bus multiplies the master, it does not replace it.** A channel on bus `b` is set to
  `master · b / 128`, so master at 0 still mutes everything. The alternative — a bus that wins
  over the master — turns the mute button into a suggestion.
- **The bus lives in the engine, not in the game.** A game that reimplemented this would keep a
  second table of channel volumes and drift from the engine's, and `stop_bus` could not leave
  the other buses alone.
- **Volume is applied to the SDL channel, not to the sample.** Changing the music bus affects
  sounds already playing, which is what a settings slider is for; scaling the bytes at load
  time would need a reload per slider drag.
- `stop_bus` halts the buses it names and nothing else, and `play_sound_on` is the only way to
  place a sound on a bus — `play_sound` keeps meaning `Bus::Sfx`, so existing code did not move.
- The C ABI grew `giochi_audio_set_bus_volume` / `giochi_audio_bus_volume`, and the header is
  generated (`scripts/gen-header.sh`), not hand-edited.

**Consequences.** Settings persist a `[u8; 4]` and call four setters; a game never touches
`Mix_Volume` itself. Effects (filters, reverb, ducking) are **not** here and remain in
`IDEAS.md` — the bus is a volume routing, not a signal graph. Verified by 11 unit tests on
the mixer (clamping, the master multiplier, `stop_bus` on a silent system) plus the FFI
round-trip in `rust_ffi.rs`, which sets and reads a bus through a running engine and refuses
the three out-of-range numbers. `play_sound_on` needs a real device, so the `§4` example is
illustrative rather than compiled.

---

## ADR-080 — The ADR-034 image probe is removed by a decode test, at a dated review

**Context.** ADR-034 probes `IMG_INIT_PNG` and `IMG_INIT_JPG` separately because
`IMG_Init` fails as a whole when any requested codec is missing. That workaround is
correct, but a workaround for a broken image has no natural expiry: left alone it
becomes permanent debt, and nobody can say whether the condition that justified it
still exists. The GIOCHI-SYSTEM rules ask for exactly that expiry date (R10), and
point out the wrong test: `SDL2_image` 2.8+ decodes PNG and JPEG through its embedded
`stb_image` (`stbi_` symbols), so asking whether `libpng`/`libjpeg` are linked
answers a different question from the one that matters.

**Decision.** The probe stays until a dated review on **2027-03-31**, and is removed
only when all three conditions hold:

1. the shipped Giochi OS image declares an `SDL2_image` that decodes both PNG and
   JPEG through SDL2 itself;
2. the **decode test** passes: `IMG_Load_RW` of a 1×1 PNG and of a 1×1 JPEG returns
   a non-null surface without consulting `IMG_INIT_*`; and
3. the decoder is the embedded one (`stbi_` marker) or an equivalent that is present
   in the image the device actually runs.

Removal means replacing ADR-034 with a new ADR that records the measurement; the
old ADR is superseded, never rewritten (the append-only rule of this file). If the
review date arrives before the image does, the date moves and the reason is written
here — the probe still does not become permanent by silence.

**Consequences.** `scripts/hardware-check.sh` performs the decode test on the device
and prints the result, and `docs/regras.md` carries the same condition in the rules
the team adopted. The BMP twin policy of ADR-036 is independent: BMP remains the
format that needs no decoder flag and is still what a codec-less image uses.

**Measured (2026-12-02, R35S, Buildroot image, glibc 2.41).** The consequence test
already passes on today's image: `libSDL2_image` 2.8.4 decodes a 1x1 PNG and a 1x1 JPEG
through `IMG_Load_RW` with `IMG_Init(0)`, and `nm -D` reports **0** `stbi_` symbols —
the decoders are linked libraries, not the embedded ones, which satisfies condition 3
by the "equivalent that is present in the image" clause. The probe still stays until
the dated review, because the engine also runs on older images and removing it early
would be the same silent-regression trap it exists to avoid. `giochi-engine --example
image_probe` is the command that produced this result; `docs/PERF_LOG.md` records it.
