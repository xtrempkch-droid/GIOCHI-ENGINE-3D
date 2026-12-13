# GIOCHI-ENGINE — C ABI Contract

**Contract version: `GIOCHI_ABI_VERSION 1` for part I (2D), `2` for part II (3D), `3` for
part III (frame statistics), `4` for part IV (networking), `5` for part V (2D physics),
`6` for parts VI–IX (particles, animation, console, hot reload), `7` for the audio buses
(additive inside part I), `8` for skinning. Current value: **`8`**.
**Engine version: `0.5.9`**
**Status: authoritative.** This document is the law of the project. If a Rust type
cannot be expressed in the C form below, the *type* is redesigned — the contract
is never relaxed.

Part I (§1–§7) is implemented and exported. Part II (§8–§12) specifies 3D and was
written before the code on purpose; it shipped in phase 14 and bumped
`GIOCHI_ABI_VERSION` to 2. Part III (§13) adds frame statistics in phase 18 and bumped it
to 3. Part IV (§§16–§19, `giochi_net_*`) adds networking and bumped it to 4. Part V (§20)
adds 2D physics and bumped it to 5. Parts VI–IX (§21–§24) add particles, animation, the
console and hot reload, and bumped it to 6. Version 7 is the one exception to the "a new
part bumps the number" shape: it adds two *symbols* to part I's audio section (§5.6) and
nothing else. **Every step has been additive: no signature from an earlier part has ever
changed, and a consumer written against version 1 keeps working against version 7
unchanged.** That is why this contract tells consumers to test
`giochi_abi_version() >= 1` rather than equality.

The header `giochi-engine-capi/include/giochi.h` is generated from the Rust crate
by `cbindgen` and must match this document exactly; `scripts/gen-header.sh --check`
enforces that in CI.

**Status: complete.** Every function below is implemented and tested. The
per-phase history is in `PROGRESS.md`; the practical guide to consuming the ABI is
`docs/C_ABI.md`.

---

## 1. Scope

The C ABI exposes the whole engine:

* lifecycle of the single engine instance,
* 2D rendering (clear, rect, texture, sprite, camera),
* texture creation/destruction,
* keyboard, mouse and gamepad queries,
* sound effects and music,
* asset reading,
* scenes, as handle + callback table.

Out of scope for ABI v1: 3D, custom shaders, render pipelines, font rendering
(`GiochiFont` is reserved), networking, and anything that requires the consumer
to hold a Rust type.

> **Networking deixou de estar fora de escopo na versão 4 da ABI.** Esta linha
> dizia o contrário e foi citada por um relatório externo como prova de que a
> engine não tem rede — era verdade em v1, deixou de ser na parte IV (ver §16).
> Fica registado o histórico em vez de apagar a frase: quem leu a versão antiga
> precisa de saber que ela mudou.

---

## 2. Ground rules

### 2.1 Handles

```c
typedef uint64_t GiochiTexture;
typedef uint64_t GiochiSound;
typedef uint64_t GiochiMusic;
typedef uint64_t GiochiScene;
typedef uint64_t GiochiFont;   /* reserved in ABI v1, no functions */
```

* `0` is the null/invalid handle. The engine never issues `0`.
* Handles are never reused, so a stale handle can never silently alias a new
  resource.
* Lifetime is explicit: whatever is created must be destroyed by the caller
  (`giochi_texture_create` → `giochi_texture_destroy`, and so on). There is no
  RAII at the boundary.
* Destroying an unknown or already-destroyed handle is a *reported error*, never
  undefined behaviour.

### 2.2 Strings

* All `const char*` parameters are **NUL-terminated UTF-8** and are only read for
  the duration of the call. The engine never retains the pointer.
* Fixed-size string buffers (`GiochiEngineConfig.title`) are truncated on a UTF-8
  character boundary and always NUL-terminated.
* Strings returned by the engine (`giochi_get_last_error`,
  `giochi_engine_video_driver`) are owned by the engine, valid until the next engine
  call on the same thread, and must not be freed or modified by the caller.

### 2.3 Errors

* Every fallible function returns `int32_t`: `0` on success, a negative code from
  [§4](#4-error-codes) on failure.
* Functions that return a handle signal failure by returning `0`; the reason is
  then available through `giochi_get_last_error()`.
* **Destructors return `int32_t`.** `giochi_texture_destroy`, `giochi_sound_destroy`,
  `giochi_music_destroy` and `giochi_scene_destroy` report
  `GIOCHI_ERROR_INVALID_HANDLE` for `0`, an unknown handle or a second destroy — a
  double destroy is always visible, never a silent success.
* `giochi_get_last_error()` is **thread-local**. It returns `""` when the last
  call succeeded, because **every function clears the slot on entry**; a stale
  message can never be mistaken for a new failure.
* No Rust `panic` may cross the boundary: every exported function is wrapped in a
  `catch_unwind` guard that reports `GIOCHI_ERROR_INTERNAL` with the panic message.
* Calls made before `giochi_engine_init`, or from a thread other than the one that
  initialised the engine, report `GIOCHI_ERROR_NOT_INITIALIZED` rather than racing.

### 2.4 Reserved fields

Every struct that crosses the boundary ends with `uint32_t _reserved[N];` with
`N >= 4`.

* The **caller must zero** `_reserved` before passing the struct to the engine.
* The **engine ignores** its contents.
* New fields may be added for a future ABI revision only when the struct's total
  size and alignment stay unchanged. Otherwise `GIOCHI_ABI_VERSION` is bumped.

### 2.5 Threading

The engine is single-threaded. All calls must be made from the thread that called
`giochi_engine_init`. `giochi_get_last_error()` is the only exception: each thread
has its own slot.

### 2.6 Panics, allocation and unwind

* Memory allocated inside the engine is owned by the engine. The consumer never
  has to free memory returned by a `giochi_*` function.
* Out-parameters are written only on success unless documented otherwise.

---

## 3. Types

All sizes assume a 64-bit target (`aarch64-unknown-linux-gnu`,
`x86_64-unknown-linux-gnu`). They are asserted by
`giochi-engine/tests/abi_layout.rs`; changing one of these numbers breaks the ABI.

### 3.1 `GiochiVec2`

```c
typedef struct GiochiVec2 {
    float    x;
    float    y;
    uint32_t _reserved[4];
} GiochiVec2;
```

| Property | Value |
|---|---|
| Size | 24 |
| Alignment | 4 |
| Rust | `giochi_engine::math::Vec2` |

### 3.2 `GiochiRect`

`x`/`y` is the top-left corner; `w`/`h` are the extents.

```c
typedef struct GiochiRect {
    float    x, y, w, h;
    uint32_t _reserved[4];
} GiochiRect;
```

| Property | Value |
|---|---|
| Size | 32 |
| Alignment | 4 |
| Rust | `giochi_engine::math::Rect` |

### 3.3 `GiochiColor`

```c
typedef struct GiochiColor {
    uint8_t  r, g, b, a;   /* a = 255 is opaque */
    uint32_t _reserved[4];
} GiochiColor;
```

| Property | Value |
|---|---|
| Size | 20 |
| Alignment | 4 |
| Rust | `giochi_engine::math::Color` |

### 3.4 `GiochiSprite`

```c
typedef struct GiochiSprite {
    GiochiTexture texture;
    float         x, y, w, h;   /* destination rect, world space */
    uint32_t      _reserved[8];
} GiochiSprite;
```

| Property | Value |
|---|---|
| Size | 56 |
| Alignment | 8 |
| Rust | `giochi_engine::render::Sprite` |

### 3.5 `GiochiCamera`

The camera maps world space to screen space:

```text
screen = viewport.center + (world - camera.position) * zoom
```

`x`/`y` are the world coordinates placed at the centre of `viewport`. A `zoom` of
`1.0` maps one world unit to one pixel.

```c
typedef struct GiochiCamera {
    float       x, y, zoom;
    GiochiRect  viewport;
    uint32_t    _reserved[4];
} GiochiCamera;
```

| Property | Value |
|---|---|
| Size | 60 |
| Alignment | 4 |
| Rust | `giochi_engine::render::Camera` |

### 3.6 `GiochiTime`

```c
typedef struct GiochiTime {
    float    delta;        /* seconds in the previous frame */
    float    elapsed;      /* seconds since engine start */
    uint64_t frame_count;  /* frames since engine start */
    uint32_t _reserved[4];
} GiochiTime;
```

| Property | Value |
|---|---|
| Size | 32 |
| Alignment | 8 |
| Rust | `giochi_engine::core::time::Time` |

`GiochiTime` is always passed **by pointer to const data**: the engine owns the
value and its lifetime is the duration of the callback.

### 3.7 `GiochiEngineConfig`

```c
typedef struct GiochiEngineConfig {
    uint32_t width;       /* physical pixels */
    uint32_t height;      /* physical pixels */
    uint32_t target_fps;  /* 0 = uncapped */
    uint32_t vsync;       /* 0 = off, non-zero = on */
    char     title[64];   /* NUL-terminated UTF-8 */
    uint32_t _reserved[8];
} GiochiEngineConfig;
```

| Property | Value |
|---|---|
| Size | 112 |
| Alignment | 4 |
| Rust | `giochi_engine::core::engine::EngineConfig` |

### 3.8 `GiochiSceneCallbacks`

Scenes at the C boundary are a callback table plus an opaque `user_data` pointer.
The engine *copies* the table when `giochi_scene_create` is called; `user_data`
must stay valid until `giochi_scene_destroy`.

```c
typedef struct GiochiSceneCallbacks {
    void* user_data;
    void (*on_enter)(void* user_data);                     /* may be NULL */
    void (*on_exit)(void* user_data);                      /* may be NULL */
    void (*update)(void* user_data, const GiochiTime* t);  /* required */
    void (*render)(void* user_data);                       /* required */
    uint32_t _reserved[4];
} GiochiSceneCallbacks;
```

| Property | Value |
|---|---|
| Size (LP64) | 56 |
| Alignment | 8 |

Callbacks must not unwind (in C++ terms: must not throw) and must not call
`giochi_engine_shutdown`. Rendering inside `render` uses the same
`giochi_render_*` functions as the main thread.

#### Callback contract

| Callback | When | Requirements |
|---|---|---|
| `on_enter` | once, when the scene is pushed or replaces another | may be `NULL`; load resources here |
| `on_exit` | once, when the scene is popped or replaced | may be `NULL`; destroy every handle created in `on_enter` |
| `update` | once per **fixed** simulation step | required; `t->delta` is the fixed timestep, not the display frame time |
| `render` | once per display frame, after the screen was cleared and before it is presented | required; do not present |

`update` may run zero, one or several times per `render`. A scene must not assume a
1:1 ratio, and must not read input in `render` to drive simulation.

#### What a callback may call

A callback runs inside the engine's frame, so it can use exactly what the engine
lends it. Using anything else returns `GIOCHI_ERROR_SCENE` with a message naming the
callback the function belongs in — never a crash, never silently wrong behaviour.

| Callback | `giochi_render_*`, `giochi_camera_*`, `giochi_sprite_draw` | `giochi_input_*`, `giochi_gamepad_*` | `giochi_sound_*`, `giochi_music_*`, `giochi_audio_*` | `giochi_texture_*` | `giochi_asset_*` |
|---|---|---|---|---|---|
| `on_enter` | yes | no | yes | yes | yes |
| `update` | no | yes | yes | yes | yes |
| `render` | yes | no | no | yes | yes |
| `on_exit` | yes | no | yes | yes | yes |
| outside a run | yes | yes | yes | yes | yes |

`on_enter`/`on_exit` are delivered by the library *outside* the frame, which is why
they have the widest access: resource loading and teardown belong there.

The texture registry is shared rather than borrowed (`Rc<TextureRegistry>`, ADR-028),
so `giochi_texture_*` works from every context, including `update`.

Engine control (`giochi_engine_init`, `giochi_engine_run`, `giochi_engine_run_scene`,
`giochi_engine_step`, `giochi_engine_shutdown`) is **not** callable from a callback;
`giochi_engine_request_quit` and `giochi_engine_is_running` are.

The engine calls `on_enter`/`on_exit` exactly once per scene and only while that
scene is on top of the stack. A scene below an overlay keeps its state and receives
no callbacks until the overlay is popped; it is **not** re-entered.

#### Scene lifetime and destroying a running scene

`giochi_scene_create` returns a handle; `giochi_engine_run_scene` blocks until the
scene quits. Each call brackets exactly one `on_enter`/`on_exit` pair and leaves the
engine's scene stack empty, so the same handle can be run again (menu → game → menu).

Destroying the handle of a scene that is currently running is an error
(`GIOCHI_ERROR_SCENE`) — stop the engine first. Destroying a scene that is not
running is always safe, and destroying it twice reports
`GIOCHI_ERROR_INVALID_HANDLE`.

#### Transitions

A `Scene` in the Rust API can ask for a transition (`Continue`/`Quit`/`Pop`); the C
ABI models this with `giochi_engine_request_quit()` and `giochi_engine_is_running()`,
which is what a callback calls when it wants the loop to stop. There is no
transition enum in ABI v1: `Quit` is the only transition a C scene needs, and
push/pop/replace are driven by the host through `giochi_engine_run_scene`.

---

## 4. Error codes

```c
enum {
    GIOCHI_ERROR_OK              =   0,
    GIOCHI_ERROR_INVALID_HANDLE  =  -1,
    GIOCHI_ERROR_INVALID_ARGUMENT=  -2,
    GIOCHI_ERROR_PLATFORM        =  -3,
    GIOCHI_ERROR_RENDER          =  -4,
    GIOCHI_ERROR_ASSET           =  -5,
    GIOCHI_ERROR_AUDIO           =  -6,
    GIOCHI_ERROR_SCENE           =  -7,
    GIOCHI_ERROR_NOT_INITIALIZED =  -8,
    GIOCHI_ERROR_UNSUPPORTED     =  -9,
    GIOCHI_ERROR_INTERNAL        = -99
};
```

These values are part of the ABI and must not be renumbered. The Rust
counterparts are `giochi_engine::error::codes`.

---

## 5. Functions

Every function below is declared in `giochi.h`. The trailing comment is the phase
of `PROGRESS.md` that implemented it, kept as history; all of them are implemented.

### 5.1 Version and diagnostics

```c
/* Always available, safe to call before giochi_engine_init. */
uint32_t    giochi_abi_version(void);      /* == GIOCHI_ABI_VERSION (8 now) */
uint32_t    giochi_engine_version(void);   /* major<<16|minor<<8|patch */
const char* giochi_get_last_error(void);   /* thread-local, never NULL */

/* Diagnostics; return 0 / 0.0 before initialisation instead of failing. */
const char* giochi_engine_video_driver(void);  /* "kmsdrm", "x11", "dummy", … */
uint32_t    giochi_engine_scene_depth(void);   /* scenes on the engine's stack */
```

`giochi_engine_video_driver` returns the driver SDL actually opened, which is how a
deployment proves the KMSDRM path was taken. The string is owned by the library and
valid until the next call on the same thread.

The header also defines the codes from §4 and `GIOCHI_MAX_ASSET_SIZE` (64 MiB) as
`#define`s, generated from `giochi-engine-capi/src/abi_types.rs`.

### 5.2 Engine lifecycle

```c
int32_t giochi_engine_init(const GiochiEngineConfig* config);  /* NULL = defaults */
void    giochi_engine_shutdown(void);                          /* idempotent */
int32_t giochi_engine_run(void);              /* blocks until quit */
int32_t giochi_engine_run_scene(GiochiScene scene);
int32_t giochi_engine_step(float frame_time); /* one iteration, never sleeps */
void    giochi_engine_request_quit(void);     /* safe inside a callback */
int32_t giochi_engine_is_running(void);       /* 1/0 */
int32_t giochi_engine_reset_quit(void);       /* re-arm after a quit */

/* Statistics, accumulated by run and by step. */
uint64_t giochi_engine_frames(void);
uint64_t giochi_engine_steps(void);
float    giochi_engine_elapsed(void);         /* seconds */
float    giochi_engine_timestep(void);        /* fixed step, seconds */
```

* `giochi_engine_init` may be called only once per process (until shutdown).
* `giochi_engine_shutdown` is idempotent. It does not free handles: destroy
  textures, sounds, music and scenes first for deterministic behaviour.
* `giochi_engine_run` pumps events, runs fixed-timestep updates and renders until
  `Escape`, the window close button or `giochi_engine_request_quit`.
* The engine clears the screen before each frame and presents after it; a scene's
  `render` callback only issues draw calls.
* `giochi_engine_run_scene` on an engine with no scene runs the loop and clears the
  screen. That is legal and is what a "loading" screen does.
* `giochi_engine_is_running` returns `0` after a run that ended through
  `giochi_engine_request_quit`, `Escape` or the window close button — the state is
  coherent for a host that checks it before running again.

**Video driver negotiation** (implemented in phase 1, in Rust, as
`Platform::new`):

| Situation | Behaviour |
|---|---|
| `SDL_VIDEODRIVER` set by the caller | Used verbatim. Never replaced, never retried. |
| `SDL_VIDEODRIVER` unset | Engine selects `kmsdrm`. |
| Engine-selected `kmsdrm` cannot start | Warning logged, retried with SDL's default desktop driver. |
| Initialisation fails in every case | `GIOCHI_ERROR_PLATFORM`; the message names the driver, SDL's error, the DRM devices present and the hints below. |

The engine never rewrites `SDL_VIDEODRIVER` when the caller set it, so a
production deployment can pin `kmsdrm` and let the engine fail loudly rather than
fall back. Hints honoured by the KMSDRM backend: `SDL_KMSDRM_REQUIRE_DRM_MASTER`,
`SDL_KMSDRM_DEVICE_INDEX`, `SDL_VIDEO_EGL_DRIVER`, `SDL_VIDEO_GL_DRIVER`.

### 5.3 Textures

```c
GiochiTexture giochi_texture_create(const char* path);                       /* phase 2 */
GiochiTexture giochi_texture_create_memory(const uint8_t* data, size_t len); /* decodes PNG/JPEG */
int32_t       giochi_texture_destroy(GiochiTexture texture);                 /* phase 2 */
uint32_t      giochi_texture_width(GiochiTexture texture);                   /* phase 2 */
uint32_t      giochi_texture_height(GiochiTexture texture);                  /* phase 2 */
```

`/* Returns 0 on failure; query giochi_get_last_error(). */`

`giochi_texture_create` goes through the engine's resource cache (phase 4): loading
the same path twice returns the same handle and charges one upload. Until phase 4
each call uploads its own texture. Width/height return `0` for an invalid handle,
and destroying an unknown or already-destroyed handle returns
`GIOCHI_ERROR_INVALID_HANDLE` — a double destroy is always reported.

`giochi_texture_create_memory` decodes an encoded image (PNG, JPEG, BMP, …) whose
format is sniffed from the bytes, so a target without a filesystem can ship its
assets inside the executable. NULL or empty input is
`GIOCHI_ERROR_INVALID_ARGUMENT`.

In the Rust API the same operations are `TextureRegistry::create_texture`,
`create_texture_from_bytes`, `create_texture_from_rgba`, `destroy_texture`,
`dimensions` and `len`, or their `RenderContext` delegations.
`create_texture_from_rgba` has no ABI v1 counterpart because it takes raw pixels
whose dimensions the caller would also have to pass.

Destroying a handle that came from the cache leaves a stale cache entry behind; the
next `giochi_texture_create` for that path detects it and reloads (ADR-022).

### 5.4 Rendering

```c
int32_t giochi_render_clear(GiochiColor color);                                         /* phase 2 */
int32_t giochi_render_draw_rect(const GiochiRect* rect, GiochiColor color);             /* phase 2 */
int32_t giochi_render_draw_texture(GiochiTexture texture,
                                   const GiochiRect* dst,
                                   const GiochiRect* src);                             /* phase 2 */
int32_t giochi_sprite_draw(const GiochiSprite* sprite);                                 /* phase 2 */
int32_t giochi_render_size(uint32_t* out_width, uint32_t* out_height);                  /* phase 2 */
void    giochi_render_present(void);                                                    /* phase 2 */
void    giochi_camera_set(const GiochiCamera* camera);                                  /* phase 2 */
void    giochi_camera_get(GiochiCamera* out_camera);                                    /* phase 2 */
```

* Coordinates are physical pixels of the window. `giochi_sprite_draw` treats the
  sprite rectangle as **world space** and applies the current camera;
  `giochi_render_draw_rect` and `giochi_render_draw_texture` operate in screen
  space.
* `src` equal to a zero rectangle means "the whole texture".
* `giochi_render_present` has no return value: presenting cannot fail in SDL2.
* `giochi_camera_get` writes the default camera (viewport = window, zoom = 1)
  when none was set.
* The camera transform, implemented in phase 2 and shared by Rust and C, is
  `screen = viewport.center + (world - camera.position) * zoom`. A `zoom` that is
  not finite or not positive is treated as `1.0`; non-finite coordinates are
  treated as `0.0`. `giochi_sprite_draw` therefore never produces NaN geometry.
* Float rectangles are rounded to SDL's integer rectangles. A destination whose
  width or height rounds to zero is a no-op that returns success.
* Drawing with an unknown handle returns `GIOCHI_ERROR_INVALID_HANDLE` and draws
  nothing.

### 5.5 Input

```c
int32_t giochi_input_key_down(uint32_t keycode);          /* phase 3 */
int32_t giochi_input_key_pressed(uint32_t keycode);       /* phase 3 */
int32_t giochi_input_key_released(uint32_t keycode);      /* phase 3 */
float   giochi_input_mouse_x(void);                       /* phase 3 */
float   giochi_input_mouse_y(void);                       /* phase 3 */
int32_t giochi_input_mouse_down(uint32_t button);         /* phase 3 */
float   giochi_input_mouse_wheel(void);                   /* phase 3 */
int32_t giochi_gamepad_connected(void);                   /* phase 3 */
float   giochi_gamepad_axis(uint32_t axis);               /* phase 3 */
int32_t giochi_gamepad_button_down(uint32_t button);      /* phase 3 */
```

* `keycode` is the SDL keycode value (`SDLK_*`) as `uint32_t`; mouse buttons use
  `SDL_BUTTON_*` (1 = left, 2 = middle, 3 = right, 4/5 = extra); controller axes
  and buttons use `SDL_CONTROLLER_AXIS_*` / `SDL_CONTROLLER_BUTTON_*`.
* Boolean results are `1`/`0`.
* `pressed`/`released` are true for exactly one frame.
* Queries are valid only after `giochi_engine_init`.

Input semantics, implemented in phase 3 and shared by Rust and C:

| Rule | Behaviour |
|---|---|
| Frame edges | `pressed`/`released` describe the frame that just ended and clear on the next update. |
| Fast taps | A key pressed **and** released between two frames reports **both** edges in that frame, so a tap is never lost. |
| Key repeat | SDL's auto-repeat (`repeat = 1`) keeps the key `down` but does not re-raise `pressed`. |
| Unknown ids | An unmapped keycode, mouse button, axis or controller button is simply "not down" / `0.0`, never an error. |
| Mouse delta | `giochi_input_mouse_*` returns absolute position; the per-frame delta is Rust-only (`MouseState::delta`). |
| Wheel | Positive values mean scroll up/away from the user. The delta accumulates within a frame and resets on the next one. |
| Gamepad axes | Normalised and clamped to `[-1.0, 1.0]`. Sticks rest at `0.0`, triggers at `-1.0` (SDL's convention). |
| Gamepad selection | The lowest-indexed device SDL maps as a game controller is player one. Device add/remove events are handled; a removal of another device is ignored. |
| No controller subsystem | Keyboard and mouse keep working; `giochi_gamepad_connected` returns `0`. The engine logs a warning at start-up. |

### 5.6 Audio

```c
GiochiSound giochi_sound_load(const char* path);                 /* phase 4 */
int32_t     giochi_sound_destroy(GiochiSound sound);             /* phase 4 */
int32_t     giochi_sound_play(GiochiSound sound, int32_t loops); /* phase 4 */
void        giochi_audio_set_volume(int32_t volume);             /* phase 4, 0..=128 */
int32_t     giochi_audio_volume(void);                           /* phase 4 */

void        giochi_audio_set_bus_volume(int32_t bus, int32_t v); /* ABI 7, phase 26.7, 0..=128 */
int32_t     giochi_audio_bus_volume(int32_t bus);                /* ABI 7, phase 26.7 */

int32_t     giochi_audio_available(void);                        /* phase 4 */

GiochiMusic giochi_music_load(const char* path);                 /* phase 4 */
int32_t     giochi_music_destroy(GiochiMusic music);             /* phase 4 */
int32_t     giochi_music_play(GiochiMusic music, int32_t loops); /* phase 4 */
void        giochi_music_pause(void);                            /* phase 4 */
void        giochi_music_resume(void);                           /* phase 4 */
void        giochi_music_stop(void);                             /* phase 4 */
int32_t     giochi_music_is_playing(void);                       /* phase 4 */
```

* `loops` is the number of *extra* repetitions: `0` plays once, `-1` loops
  forever. Any value below `-1` is treated as `-1`.
* A failing audio device degrades gracefully: `load`/`play` return
  `GIOCHI_ERROR_AUDIO` while the rest of the engine keeps running.
  `giochi_audio_available` lets a consumer check once at start-up instead of
  provoking a failure (it mirrors `AudioSystem::is_available`, phase 4).
* `giochi_audio_set_volume` clamps to `0..=128`; out-of-range values are never an
  error.
* Destroying a music handle stops playback first, so the mixer never holds a freed
  stream.
* Sound effects have 16 mixing channels; playing more than that steals the oldest
  channel (SDL_mixer's behaviour).
* **Buses** (phase 26.7): `0` master, `1` SFX, `2` music, `3` UI. A bus is a
  multiplier on the master — a channel on bus `b` plays at `master * b / 128` — so
  the master at `0` still mutes everything. `giochi_audio_set_volume` and
  `giochi_audio_set_bus_volume(0, v)` are the same value. An unknown bus number is
  ignored (the setter does nothing, the getter returns `0`), never an error.
  `giochi_audio_bus_volume` returns the *effective* volume, not the slider: with the
  master at 64 and the music bus at 64 it returns 32.

### 5.7 Assets

```c
int32_t giochi_asset_size(const char* path, size_t* out_size);                       /* phase 4 */
int32_t giochi_asset_read(const char* path,
                          uint8_t* buffer,
                          size_t capacity,
                          size_t* out_read);                                         /* phase 4 */
```

`giochi_asset_read` writes exactly the file's size into `buffer` and reports it
through `out_read`; the buffer contents past `out_read` are untouched. The engine
never allocates the buffer, so the caller owns the memory and the size policy.

Assets larger than `GIOCHI_MAX_ASSET_SIZE` (64 MiB) are rejected with
`GIOCHI_ERROR_ASSET`. `giochi_asset_read` fails instead of truncating when
`capacity` is smaller than the file.

```c
#define GIOCHI_MAX_ASSET_SIZE (64u * 1024u * 1024u)
```

### 5.8 Scenes

```c
GiochiScene giochi_scene_create(const GiochiSceneCallbacks* callbacks);  /* phase 5 */
int32_t     giochi_scene_destroy(GiochiScene scene);                     /* phase 5 */
```

`giochi_scene_create` copies the callback table and returns `0` if `callbacks`,
`update` or `render` is `NULL`.

---

## 6. What the ABI deliberately does not have

| Not exposed | Reason |
|---|---|
| `GiochiRenderContext*` as a first-class object | ABI v1 uses a single engine-owned context behind `giochi_render_*`; no opaque pointer leaks into headers (ADR-012). |
| Rust `String`, `Vec`, `Rc`, `Box`, traits, generics | Cannot be expressed in C; handles replace them. |
| `GiochiSprite` by-value arrays | Callers pass one sprite pointer per call; batching is a phase 2 internal optimisation. |
| Font rendering | TTF text rendering is not part of phases 0–8; `GiochiFont` exists only so the typedef can be added without an ABI break. |
| `GiochiTextureSize` | Texture sizes are returned through two `uint32_t*` out-parameters instead, which keeps the function count and the struct count down. The Rust API's `TextureSize` is a convenience mirror, not an ABI type. |

---

## 7. Compliance checklist

| Requirement | Where it is enforced |
|---|---|
| `giochi.h` is generated by `cbindgen` and diffed against the committed header | `scripts/gen-header.sh --check`, run by `scripts/ffi-smoke.sh` and CI |
| Every error path sets the thread-local message | `state::fail` / `invalid_argument` / `unavailable`, asserted throughout `tests/rust_ffi.rs` |
| No function unwinds across the boundary | every export is wrapped in `state::guard` (`catch_unwind`) |
| `rust_ffi`, `c_smoke` and `python_smoke` exercise version, lifecycle, texture, render and scene paths | `cargo test -p giochi-engine-capi` and `scripts/ffi-smoke.sh` |
| `GIOCHI_ABI_VERSION` matches `giochi_abi_version()` and is `>= giochi_engine::ABI_VERSION` | `tests::abi_version_matches_contract`, plus a `const` assertion in `abi_types.rs` |
| A part I consumer keeps working after part II ships — it tests `>= 1`, never `== 1` | `c_smoke.c`, which asserts exactly that |
| The C structs have the documented size and alignment | `tests/rust_ffi.rs::abi_type_layouts_match_the_contract` and `giochi-engine/tests/abi_layout.rs` |

---

# Part II — 3D (ABI version 2, phases 9–14)

**Status: exported, `GIOCHI_ABI_VERSION 2`.** This part was written *before* the code,
which is the rule that made part I work: a type that cannot be expressed here gets
redesigned now, not after six phases of callers depend on it. It was revised once during
phase 14, when the implementation showed that `giochi_renderer3d_draw_mesh` could not work
without a colour (§10.7) — part II had not shipped, so that was the moment to fix it.

Version 1 consumers keep working: part I is unchanged, and every 3D symbol is additive.
The version rule for a consumer is "at least the version I was built for", which is what
`c_smoke.c` asserts.

## 8. How 3D differs from 2D at the boundary

The 2D ABI hides a single engine-owned renderer behind `giochi_render_*` (ADR-012). 3D
cannot use that shape: a game may want a 2D overlay and a 3D scene, and the two
renderers are different subsystems that cannot share a canvas. So 3D gets an **opaque
engine pointer** instead of global functions:

```c
typedef struct GiochiEngine3D GiochiEngine3D;   /* opaque, no layout in the header */
```

Rationale: a `glow::Context` and a `sdl2::video::GLContext` have no C representation at
all, and the 3D renderer's size legitimately changes between releases. An opaque pointer
is the only honest form. This is a deliberate divergence from part I, recorded in
ADR-039.

## 9. Types

### 9.1 `GiochiColor3D`

16 bytes of data plus reserved; every field is a float in `0.0..=1.0`.

```c
typedef struct GiochiColor3D {
    float    r, g, b, a;
    uint32_t _reserved[4];
} GiochiColor3D;                     /* size 32, align 4 */
```

Out-of-range values are clamped by the renderer rather than rejected: a shader
uniform of `2.0` is a caller bug, not a reason to fail a frame.

### 9.2 `GiochiVec3` and `GiochiQuat`

The 3D path cannot use `glam` types across the boundary, so vectors are plain arrays
with a struct wrapper for readability.

```c
typedef struct GiochiVec3 {
    float    x, y, z;
    uint32_t _reserved[4];
} GiochiVec3;                        /* size 28, align 4 */

typedef struct GiochiQuat {
    float    x, y, z, w;
    uint32_t _reserved[4];
} GiochiQuat;                        /* size 32, align 4 */
```

`GiochiQuat` is `(x, y, z, w)` — **not** `(w, x, y, z)`. The order is stated here because
transposing it produces a camera that is subtly wrong rather than visibly broken.

### 9.3 `GiochiTransform3D`

```c
typedef struct GiochiTransform3D {
    GiochiVec3 position;
    GiochiQuat rotation;
    GiochiVec3 scale;
    uint32_t   _reserved[4];
} GiochiTransform3D;                 /* size 104, align 4 */
```

Applied in the order scale → rotation → translation, the same order every scene graph
uses. Documented because getting it wrong looks like a broken pivot.

### 9.4 `GiochiCamera3D`

```c
typedef struct GiochiCamera3D {
    GiochiVec3 position;
    GiochiVec3 target;
    GiochiVec3 up;
    float      fov_y;                /* radians, vertical */
    float      near_plane;
    float      far_plane;
    float      aspect;               /* width / height; 0 = use the drawable */
    uint32_t   _reserved[4];
} GiochiCamera3D;                    /* size 116, align 4 */
```

`aspect == 0.0` means "ask the renderer", which is what a console wants: the panel's
real size is authoritative, the same rule ADR-035 established for 2D.

### 9.4a `GiochiDirectionalLight`

```c
typedef struct GiochiDirectionalLight {
    GiochiVec3 direction;        /* the way the light travels, normalised */
    GiochiColor3D color;         /* colour and intensity; values above 1 blow out */
    float      ambient;          /* 0..1 */
    float      specular;         /* >= 0 */
    float      shininess;        /* >= 1, the specular exponent */
    uint32_t   _reserved[4];
} GiochiDirectionalLight;        /* size 88, align 4 */
```

Phase 13 introduced this for `BuiltinShader::Phong`, and §10.4a takes one. The struct was
written down in §9.4a one revision before the function that consumes it, on purpose: rule
R5 is that the C form is decided *now*, and because it is `#[repr(C)]` with primitive
members only, adding `giochi_renderer3d_set_light(GiochiEngine3D*,
const GiochiDirectionalLight*)` was a header change and nothing else.

`direction` follows the photons, not the eye: `(0, -1, 0)` lights a floor from above.
A reader who assumes the opposite convention gets a scene lit from underneath, which is
why the field carries the comment.

`giochi_renderer3d_set_light` sanitises on entry exactly as the Rust
`RenderContext3D::set_light` does, so a C caller cannot produce a black frame by zeroing
`shininess` (where `pow(x, 0)` is 1 everywhere) or by passing a zero-length direction
(which normalises to NaN). The sanitised values are what the renderer stores and what a
subsequent read of the light returns.

### 9.4b `GiochiFog`

```c
typedef struct GiochiFog {
    GiochiColor3D color;         /* the colour geometry fades into */
    float         start;         /* linear: distance where fog begins */
    float         end;           /* linear: distance where the colour is full */
    float         density;       /* 0 = linear; > 0 = exponential-squared */
    uint32_t      enabled;       /* 0 or 1 */
    uint32_t      _reserved[2];
} GiochiFog;                     /* size 56, align 4 */
```

Fog is engine state, like the light, and is **off** by default. A caller enables it with
`giochi_renderer3d_set_fog`; the linear range is `start..end` (world units from the eye),
and `density > 0` selects the exponential-squared curve instead, ignoring the range.
Values are sanitised on entry: non-finite fields become usable numbers and an `end` that
is not after `start` is widened by one unit, so the shader never divides by zero. A NULL
pointer is `GIOCHI_ERROR_INVALID_ARGUMENT` and leaves the current fog untouched.

### 9.4c `GiochiBloom`

```c
typedef struct GiochiBloom {
    float    strength;           /* additive glow, 0..=4 */
    float    threshold;          /* luma below this does not bloom, 0..=1 */
    float    radius;             /* blur radius in half-res texels, 0.5..=4 */
    uint32_t _reserved[2];
} GiochiBloom;                   /* size 20, align 4 */
```

`giochi_renderer3d_set_bloom` enables the effect; a NULL pointer disables it. The
settings are sanitised on entry, so a `NaN` cannot reach the shader. Bloom renders the
scene to a texture even at scale 1.0 and composites with the upscale, so it does not add
a pass when `GIOCHI_RENDER_SCALE` is also active.

### 9.5 Handles

3D resources follow the same `u64`, `0`-is-invalid rule as 2D. They live in a **separate**
registry: a `GiochiTexture` and a `GiochiGlTexture` are different resources with
different lifetimes, and letting one be passed where the other is expected is a mistake
worth making impossible.

```c
typedef uint64_t GiochiMeshHandle;      /* 0 invalid */
typedef uint64_t GiochiShaderHandle;    /* 0 invalid */
typedef uint64_t GiochiGlTextureHandle; /* 0 invalid */

typedef struct GiochiVertex3D {
    float    position[3];   /* model space */
    float    normal[3];     /* normalised on upload; (0,0,0) = derived from triangles */
    float    uv[2];         /* 0.0..=1.0; (0,0) if the mesh has none */
    uint8_t  joints[4];     /* ABI 8: bone indices, 0..31 */
    uint8_t  weights[4];    /* ABI 8: 0..255 == 0.0..1.0 */
    uint32_t _reserved[2];
} GiochiVertex3D;           /* size 48, align 4 */
```

**`weights == {0,0,0,0}` means "not skinned"** (ABI 8). This is the compatibility rule: an
ABI 7 consumer zeroed the whole struct, and those vertices must render exactly as before
rather than collapse onto bone 0. The engine uploads no skin buffer when every vertex is
rigid, so a static mesh pays nothing for the feature.

The size grew from 40 to 48 bytes, which is why `GIOCHI_ABI_VERSION` moved to 8: the array
stride is part of the contract. No symbol changed, so an ABI 7 binary keeps working against
an ABI 7 library; only a rebuild sees the new fields.

`giochi_renderer3d_draw_mesh_skinned` takes `const GiochiMat4* bones` with a count of
`1..=32`. `GiochiMat4` is 16 column-major floats plus a reserved tail and exists in the
header **only** for this array — the engine still composes the model and the
view-projection from `GiochiTransform3D` and `GiochiCamera3D` (§11). A glTF bone index above
31 is rejected by the loader with a message naming the vertex.

Ownership: `giochi_mesh_destroy` and `giochi_shader_destroy` release them. Textures are
created through `giochi_gl_texture_create` (or `giochi_gl_texture_create_rgba` for
pixels a caller generated) and released with `giochi_gl_texture_destroy`. Nothing is
freed on engine shutdown — a caller that leaks a mesh leaks it, exactly as in part I.

A 3D texture is **not** a `GiochiTexture`: the 2D one wraps an `sdl2::render` texture
that raw GLES cannot sample. The two registries are separate, so a 2D handle passed to
`giochi_renderer3d_draw_mesh_textured` is `GIOCHI_ERROR_INVALID_HANDLE` rather than a
wrong-colour draw.

## 10. Functions (phase 14)

```c
/* 10.1 Lifecycle — opaque engine pointer */
GiochiEngine3D* giochi_engine3d_create(const GiochiWindowConfig* config);
void            giochi_engine3d_destroy(GiochiEngine3D* engine);
int32_t         giochi_engine3d_begin_frame(GiochiEngine3D* engine);
int32_t         giochi_engine3d_end_frame(GiochiEngine3D* engine);

/* 10.2 Camera and transforms — by value, no allocation */
GiochiCamera3D    giochi_camera3d_new(void);
void              giochi_camera3d_look_at(GiochiCamera3D* camera,
                                          GiochiVec3 position, GiochiVec3 target);
GiochiTransform3D giochi_transform3d_identity(void);
GiochiTransform3D giochi_transform3d_from_translation(GiochiVec3 translation);

/* 10.3 Meshes and shaders */
int32_t giochi_mesh_load_obj(const char* path, GiochiMeshHandle* out);
int32_t giochi_mesh_create_cube(float size, GiochiMeshHandle* out);
int32_t giochi_mesh_create(const GiochiVertex3D* vertices, uint32_t vertex_count,
                           const uint32_t* indices, uint32_t index_count,
                           GiochiMeshHandle* out);
int32_t giochi_mesh_destroy(GiochiMeshHandle mesh);
int32_t giochi_shader_load(const char* vert_path, const char* frag_path,
                           GiochiShaderHandle* out);
int32_t giochi_shader_builtin(int32_t which, GiochiShaderHandle* out);
int32_t giochi_shader_destroy(GiochiShaderHandle shader);

/* 10.4 Drawing */
int32_t giochi_renderer3d_clear(GiochiEngine3D* engine, GiochiColor3D color);
int32_t giochi_renderer3d_draw_mesh(GiochiEngine3D* engine,
                                    GiochiMeshHandle mesh,
                                    GiochiShaderHandle shader,
                                    const GiochiTransform3D* model,
                                    const GiochiCamera3D* camera,
                                    GiochiColor3D color);
int32_t giochi_renderer3d_draw_mesh_textured(GiochiEngine3D* engine,
                                             GiochiMeshHandle mesh,
                                             GiochiShaderHandle shader,
                                             GiochiGlTextureHandle texture,
                                             const GiochiTransform3D* model,
                                             const GiochiCamera3D* camera,
                                             GiochiColor3D tint);

/* 10.3a GL textures — the 3D counterpart of giochi_texture_* */
GiochiGlTextureHandle giochi_gl_texture_create(const char* path);
GiochiGlTextureHandle giochi_gl_texture_create_rgba(const uint8_t* pixels,
                                                    uint32_t width, uint32_t height);
int32_t               giochi_gl_texture_destroy(GiochiGlTextureHandle texture);
uint32_t              giochi_gl_texture_width(GiochiGlTextureHandle texture);
uint32_t              giochi_gl_texture_height(GiochiGlTextureHandle texture);

/* 10.4a Lighting — the input GIOCHI_SHADER_PHONG reads */
int32_t giochi_renderer3d_set_light(GiochiEngine3D* engine,
                                    const GiochiDirectionalLight* light);

/* 10.4b Fog — applied by every built-in shader */
int32_t giochi_renderer3d_set_fog(GiochiEngine3D* engine,
                                  const GiochiFog* fog);

/* 10.4c Frustum culling — on by default; 0 disables it for an A/B */
int32_t giochi_renderer3d_set_frustum_culling(GiochiEngine3D* engine,
                                              uint32_t enabled);

/* 10.4d Bloom — NULL disables it */
int32_t giochi_renderer3d_set_bloom(GiochiEngine3D* engine,
                                    const GiochiBloom* bloom);
```

Every one returns `int32_t` and reports through `giochi_get_last_error()`, unchanged from
part I. `giochi_engine3d_create` is the single exception: it returns `NULL` on failure,
because a caller cannot use an error code without an engine to read it from — the same
pattern SDL uses for `SDL_CreateWindow`.

### 10.5 Where the engine argument is implicit

`giochi_mesh_*` and `giochi_shader_*` take no engine. Meshes and shaders are GL objects
that belong to the renderer that made them, so they have to act on *some* engine; the
rule is that they act on the **most recently created engine on this thread**. Creating a
second engine on the same thread is refused (`NULL`, `GIOCHI_ERROR_INVALID_ARGUMENT`)
rather than silently retargeting them, so "most recently created" is always "the only
one". This mirrors part I, where `giochi_texture_*` also takes no handle (ADR-012).

### 10.6 Built-in shaders

```c
#define GIOCHI_SHADER_FLAT     0   /* one Lambert term; the phase 11 default */
#define GIOCHI_SHADER_TEXTURED 1   /* texture2D plus the same term */
#define GIOCHI_SHADER_PHONG    2   /* directional Blinn-Phong, phase 13 */
```

`giochi_shader_builtin` compiles one of the three the crate ships (`include_str!`ed from
`shaders/*.vert`/`.frag`), so a C caller draws something without writing GLSL. §11 still
holds: there is no function that takes shader **source** as a string, and
`giochi_shader_load` is the only way to supply your own.

`GIOCHI_SHADER_PHONG` reads the engine's light. Until a caller sets one, the default is
what it gets: a white sun from above, ambient 0.3, specular 0.25 at 24. A caller that
sets a light keeps it for every later frame on that engine — the light is engine state,
not a per-draw argument, because `GiochiTransform3D` and `GiochiCamera3D` already fill
the by-value slots that GLES 2.0 uniform limits make affordable.

A NULL `light` is `GIOCHI_ERROR_INVALID_ARGUMENT` and leaves the current light untouched;
an engine pointer that is not the live one for this thread is `GIOCHI_ERROR_INVALID_HANDLE`.
Both match §10.5.

### 10.6a Building a mesh from vertices

`giochi_mesh_create` is the C counterpart of `RenderContext3D::create_mesh`: it exists so
a game can draw geometry it generated itself — terrain, a procedural shape — instead of
only a cube or an imported OBJ. The vertex layout is public because the caller fills the
array; the type is not the crate's internal `Vertex` (32 bytes, no reserved words), so
the two can evolve independently.

Rules, all enforced with `GIOCHI_ERROR_INVALID_ARGUMENT`:

* `vertices` and `indices` non-NULL, both counts non-zero;
* `index_count` a multiple of three (whole triangles only);
* every index below `vertex_count` — an out-of-range index is an out-of-bounds GPU read
  that renders as a flickering surface with no GL error;
* every `position` finite. A `NaN`/infinite `normal` is treated like `(0, 0, 0)`.

A zero normal is **not** "flat shading": `normalize(vec3(0.0))` is undefined in GLSL ES
1.00, so the surface is grey on one driver and black on another, with no GL error. The
engine derives the face normal from the triangles instead — the same rule the OBJ loader
applies to a file with no `vn` — and renormalises whatever unit-length normal the caller
passed.

### 10.7 Why `draw_mesh` takes a colour

An earlier draft of this section did not have the `GiochiColor3D` parameter, on the
assumption that a mesh would carry its own. It cannot: a mesh in part II is geometry with
no material, and `flat`/`phong` shade it with `u_color`. Without the parameter every draw
would take the background colour and be invisible. Part II has not shipped, so the
signature is fixed here rather than worked around with hidden state — the alternative,
`giochi_renderer3d_set_color`, would make the colour an implicit property of the call
order.

### 10.8 `GiochiWindowConfig`

```c
typedef struct GiochiWindowConfig {
    uint32_t width;          /* physical pixels */
    uint32_t height;
    uint32_t fullscreen;     /* 0 = windowed; KMSDRM is fullscreen regardless */
    uint32_t _reserved[8];
} GiochiWindowConfig;        /* size 44, align 4 */
```

The same type the Rust side calls `WindowConfig`, so there is nothing to keep in step.
`giochi_engine3d_create(NULL)` uses 1280x720.

## 11. What part II deliberately does not have

| Not exposed | Reason |
|---|---|
| A `GiochiEngine3D` struct layout | Holds `glow::Context`; no C representation exists (ADR-039). |
| `GiochiMat4` as a public type | Matrices are computed by the engine from `GiochiTransform3D` and `GiochiCamera3D`; exposing them invites callers to depend on the multiplication order. |
| GLSL source as a string parameter | Shaders are files (`giochi_shader_load`) or built-ins, per R10. A string parameter would put the whole shader text in the ABI. |
| VAO/OES extension exposure | Whether VAOs are core depends on the GLES version; the renderer abstracts it (fase 11) and callers never see it. |
| A 3D scene callback table | Phase 14 is a draw API, not a loop. A caller drives its own loop, which is what a 3D game does anyway. |

## 12. Compliance checklist for part II

| Requirement | Enforced by |
|---|---|
| Every 3D type is `#[repr(C)]` with `_reserved` | `giochi-engine-3d/tests/abi_layout_3d.rs` (phase 14), mirroring `abi_layout.rs` |
| Handles are `u64` with `0` invalid | `tests/rust_ffi_3d.rs` |
| `giochi_abi_version()` is at least 2, and agrees with the header's `GIOCHI_ABI_VERSION` | `python_smoke_3d.py`, `rust_ffi_3d.rs` |
| No `glow`, `glam` or `sdl2` type appears in a public struct field | the same test that checks the 2D crate's rule (ADR-032) |
| 3D additions never change a part I signature | `git diff` review plus `c_smoke.c` continuing to pass untouched |
| The sizes in §9 are the ones a C compiler produces | `c_smoke_3d.c` `_Static_assert`s them — 28, 32, 88 |
| Every type this document names is in `giochi.h` | `scripts/gen-header.sh --check`. A type defined here but missing from `cbindgen.toml`'s `include` is silently not emitted; `GiochiDirectionalLight` was, until the third audit |
| Every function in §10 exists and is exported | `scripts/ffi-smoke.sh` links each one from C. A documented-but-unimplemented function is a link error at the consumer, which is how the missing `giochi_renderer3d_set_light` would have been caught before shipping — and, later, the four `giochi_gl_texture_*` functions this section named before they existed |
| A textured mesh actually samples the texture | `giochi-engine-3d/tests/textures_3d.rs` reads the framebuffer and requires both halves of a two-colour texture; `c_smoke_3d.c` links and calls the C path |
| `GiochiVertex3D` is 48 bytes, `weights` all zero means rigid, and a mesh built from it uploads | `c_smoke_3d.c` `_Static_assert`-free `sizeof` check plus `giochi_mesh_create`; `rust_ffi_3d.rs::a_mesh_built_from_raw_vertices_is_uploaded` covers the argument rejections |
| An OBJ with more than a primitive draws | `giochi-engine-3d/tests/obj_models.rs` generates a torus knot at runtime and reads the framebuffer back |

# Part III — Frame statistics (ABI version 3, phase 18)

Part III is one function and one struct. It exists because phase 15 built a profiler that
only a Rust host could read: a C consumer could drive the engine and get `fps` nowhere.

Everything here is additive. `GIOCHI_ABI_VERSION` moves to `3`, the header's existing
declarations are byte-identical to version 2, and the four consumers in
`scripts/ffi-smoke.sh` — two of which were written against version 2 — keep passing
without being edited beyond relaxing their version assertion to `>= 2`.

## 13. Types and functions

### 13.1 `GiochiFrameStats`

```c
typedef struct GiochiFrameStats {
    uint64_t frame_time_ns;      /* wall-clock frame period */
    uint64_t cpu_time_ns;        /* time the engine spent computing the frame */
    uint64_t update_ns;          /* "update" scope */
    uint64_t render2d_ns;        /* 2D rendering */
    uint64_t render3d_ns;        /* 3D rendering */
    uint64_t audio_ns;           /* audio mixing */
    float    fps;                /* smoothed, as the debug overlay shows it */
    uint32_t draw_calls;         /* backend draw calls issued */
    uint32_t sprites_drawn;      /* sprites submitted to the backend */
    uint32_t meshes_drawn;       /* meshes submitted to the backend */
    uint32_t frames;             /* frames measured so far this run */
    uint64_t vertices_uploaded;  /* GPU vertex uploads */
    uint64_t bytes_uploaded;     /* GPU byte uploads */
    uint32_t _reserved[8];       /* must be zero */
} GiochiFrameStats;
```

**Size: 120 bytes, alignment: 8 bytes.** A C consumer allocates this struct itself, so
the layout is part of the contract: `c_smoke.c` and `python_smoke.py` assert the size and
two offsets, and `abi_types.rs` asserts the same numbers at compile time.

It is a **projection** of the Rust `FrameStats`, not a re-export of it. The C surface
carries what a host needs to display or log a frame budget and stays narrower than the
Rust type, so an internal measurement added to the engine does not widen the ABI. The
conversion is an explicit `From` in `abi_types.rs`, which fails to compile when the Rust
struct gains a field — a deliberate speed bump.

**Every field is zero when the library was built without the `profiling` feature**
(ADR-042). This is not an error and does not change the return code: the engine reports
what it measured, and without the feature it measures nothing. `frames` distinguishes the
two states — a measuring build counts frames, a non-measuring one leaves it at zero.

### 13.2 `giochi_engine_frame_stats`

```c
int32_t giochi_engine_frame_stats(GiochiFrameStats* out_stats);
```

Copies the statistics of the most recently completed frame into `out_stats`.

| Condition | Result |
|---|---|
| `out_stats == NULL` | `GIOCHI_ERROR_INVALID_ARGUMENT`, message names `out_stats`; the struct is not written |
| Engine not initialised | `GIOCHI_ERROR_NOT_INITIALIZED`; the struct is not written |
| Engine busy (re-entered from a callback on the same thread) | `GIOCHI_ERROR_SCENE`, the code the boundary already uses for "the engine is on the stack" |
| Otherwise | `GIOCHI_OK`, and `out_stats` is fully written, `_reserved` zeroed |

`out_stats` is caller-owned and is **only written on success**, so a failed call cannot
half-update a struct the host is already displaying.

## 14. What part III deliberately does not have

- **No per-frame history.** `FrameTimeSummary` (p50/p99 over a window) is not projected:
  percentiles are a display concern with no single right window, and a host that wants
  them can keep its own ring of `frame_time_ns`.
- **No `gpu_time_hint_ns`.** The Rust type has it and it is always zero — GLES 2.0 has no
  timer query and `sdl2::render` exposes none. A field that is permanently zero invites a
  consumer to display a number that is not measured.
- **No setters, no reset.** The measurement window belongs to the engine's run.
- **No struct-by-value return.** `giochi_engine_frame_stats` writes through a pointer and
  returns a status, matching `giochi_asset_size`; a 120-byte return in a register pair is
  an ABI detail no consumer should have to know.

## 15. Compliance checklist for part III

| Requirement | Enforced by |
|---|---|
| `giochi_abi_version() >= 3` and agrees with `GIOCHI_ABI_VERSION` | `python_smoke.py`, `rust_ffi.rs`, `c_smoke.c` |
| `GiochiFrameStats` is 120 bytes, alignment 8, offsets stable | `_Static_assert` in `c_smoke.c`, `ctypes.sizeof`/`offset` in `python_smoke.py`, `const` asserts in `abi_types.rs` |
| Reserved words are zeroed by the library | `c_smoke.c` and `python_smoke.py` memset the struct to `0xAB` first, then check all eight words |
| `NULL` is rejected without writing | `c_smoke.c`, `python_smoke.py` |
| Version 1 and 2 consumers keep working untouched | `c_smoke_3d.c` and `python_smoke_3d.py` assert `>= 2` and otherwise unchanged; `c_smoke.c` still asserts `>= 1` |
| The function is exported and reachable from C and Python | `scripts/ffi-smoke.sh` links and calls it from both |

---

# Part IV — Networking (ABI v4)

Rede P2P host-autoritativa com *Interest Management*. Implementada no crate
`giochi-net` (transporte próprio, zero dependência) e exposta aqui.

A versão passa de 3 para **4**. A mudança é puramente aditiva: nada do que
existia mudou de assinatura ou de layout.

## 16. Types

```c
#define GIOCHI_NET_MAX_INIMIGOS 64

typedef struct {
    uint16_t id;
    float    x;
    float    z;
    uint16_t hp;
    uint8_t  tipo;        /* o significado é do jogo */
    uint8_t  fase_chefe;  /* 0 = não é chefe */
} GiochiNetInimigo;       /* 16 bytes, alinhamento 4 */

typedef struct {
    uint32_t tick;        /* crescente; use para descartar snapshot velho */
    uint32_t total;       /* quantos inimigos a área de interesse continha */
    uint32_t escritos;    /* quantos foram copiados para `inimigos` */
    uint32_t capacidade;  /* quantos cabem: sempre GIOCHI_NET_MAX_INIMIGOS */
    GiochiNetInimigo inimigos[GIOCHI_NET_MAX_INIMIGOS];
} GiochiNetSnapshot;      /* 1040 bytes */

typedef struct {
    uint32_t tick;
    float    mover_x, mover_z;
    float    mirar_x, mirar_z;
    uint32_t acoes;                     /* bitmask do jogo */
    float    camera_x, camera_z;
} GiochiNetInput;         /* 32 bytes */

#define GIOCHI_NET_MAX_GLOBAL 1200

typedef struct {
    uint32_t tick;        /* crescente; use para descartar estado velho */
    uint32_t total;       /* tamanho real do payload */
    uint32_t escritos;    /* quantos bytes foram copiados para `dados` */
    uint32_t capacidade;  /* quantos cabem: sempre GIOCHI_NET_MAX_GLOBAL */
    uint8_t  dados[GIOCHI_NET_MAX_GLOBAL]; /* opaco: o jogo interpreta */
} GiochiNetGlobal;        /* 1216 bytes */
```

`GiochiNetInimigo` carrega os tipos exactos, sem quantização: `x`/`z` são o valor que
o host pôs no fio e `hp` é um inteiro de 16 bits inteiro. No protocolo v1 a posição
viajava como centímetros em `u16` — uma coordenada negativa chegava à C API como `0.0`
— e `hp` viajava num só byte. Quem só usa a API C não teve de mudar nada; o valor é
que passou a chegar certo.

`GiochiNetGlobal` é o par de `giochi_net_broadcast`: o host publica onda, torre,
chefe e loja como bytes opacos, e o cliente lê o último estado recebido. Também
aqui `total > escritos` significa truncamento; o protocolo mantém o payload
abaixo de `GIOCHI_NET_MAX_GLOBAL`, então na prática não trunca.

**`total` contra `escritos` é a parte que o consumidor não pode ignorar.**
`GiochiNetSnapshot` tem tamanho fixo porque C não tem `Vec`, mas a engine pode ter
mais inimigos na área do que cabem no array. Quando `total > escritos` houve
truncamento: o jogo desenhou menos inimigos do que existem, e eles atacam a torre
invisíveis. Reporte isso — HUD, log, o que for — em vez de assumir que `escritos`
é o mundo.

## 17. Functions

| Função | Papel | Retorno |
|---|---|---|
| `uint64_t giochi_net_host_create(uint16_t porta)` | sobe um host; `0` = porta efêmera | handle, `0` = falha |
| `uint64_t giochi_net_client_join(const char* endereco)` | entra numa partida (`"ip:porta"`) | handle, `0` = falha |
| `int32_t giochi_net_destroy(uint64_t)` | liberta o nó | 0 / erro |
| `int32_t giochi_net_local_port(uint64_t)` | porta de escuta (descobre a efêmera) | porta / negativo |
| `int32_t giochi_net_player_id(uint64_t)` | id atribuído pelo host | id / `0` = ainda não |
| `int32_t giochi_net_pump(uint64_t)` | bombeia a rede; chamar a cada frame | 0 / erro |
| `int32_t giochi_net_send_input(uint64_t, const GiochiNetInput*)` | cliente manda input | 0 / erro |
| `int32_t giochi_net_poll_input(uint64_t, GiochiNetInput*, uint8_t* id, uint32_t* escritos)` | host lê input | 0 / erro |
| `int32_t giochi_net_set_camera_pos(uint64_t, float, float)` | cliente repõe a câmera | 0 / erro |
| `int32_t giochi_net_set_area(uint64_t, uint8_t jogador, float raio)` | host define o AOI de um cliente | 0 / erro |
| `int32_t giochi_net_host_snapshot(uint64_t, const GiochiNetInimigo*, uint32_t n)` | host publica o mundo | 0 / erro |
| `int32_t giochi_net_broadcast(uint64_t, const uint8_t*, uint32_t)` | host manda estado global | 0 / erro |
| `int32_t giochi_net_poll_snapshot(uint64_t, GiochiNetSnapshot*)` | cliente lê o snapshot | 0 / `1` / erro |
| `int32_t giochi_net_poll_snapshot_filtered(uint64_t, GiochiNetSnapshot*, uint32_t max)` | idem, com teto | 0 / `1` / erro |
| `int32_t giochi_net_poll_global(uint64_t, GiochiNetGlobal*)` | cliente lê o estado global do host | 0 / `1` / erro |

### As exceções à regra "0 ou negativo"

`giochi_net_poll_snapshot` e `giochi_net_poll_global` devolvem **`1`**
(`GIOCHI_NET_AGUARDE`) quando não há snapshot/estado novo. O host publica a
15 Hz e o jogo chama a 60 Hz, então "ainda não chegou" é o caso **normal**, não
erro.

A alternativa — devolver `0` com `total == 0` — juntaria "nada chegou" com "chegou
e não há inimigo na área". O cliente precisa dos dois separados: no primeiro ele
interpola a posição anterior, no segundo ele limpa a tela.

### Quem chama o quê

```c
/* host */
uint64_t h = giochi_net_host_create(47721);
giochi_net_set_area(h, 1, 900.0f);            /* raio do que o cliente 1 vê */
while (rodando) {
    giochi_net_pump(h);                        /* recebe input */
    GiochiNetInput in; uint8_t quem; uint32_t n;
    while (giochi_net_poll_input(h, &in, &quem, &n) == 0 && n == 1) {
        simular(quem, &in);
    }
    simular_mundo();
    giochi_net_host_snapshot(h, meus_inimigos, total);   /* filtra por AOI */
    giochi_net_broadcast(h, &onda, sizeof onda);         /* estado global */
}

/* cliente */
uint64_t c = giochi_net_client_join("10.55.0.2:47721");
while (rodando) {
    giochi_net_pump(c);
    giochi_net_send_input(c, &meu_input);      /* a câmera vai no input */
    GiochiNetSnapshot s;
    if (giochi_net_poll_snapshot(c, &s) == 0) {
        if (s.total > s.escritos) { log_truncado(s.total, s.escritos); }
        desenhar(s.inimigos, s.escritos);
    }
    GiochiNetGlobal g;
    if (giochi_net_poll_global(c, &g) == 0) {
        aplicar_estado_global(g.dados, g.escritos);
    }
}
```

## 18. What part IV deliberately does not have

- **Nenhum tipo Rust atravessa a fronteira.** O `Cliente` e o `Host` são
  `u64` opacos; o registro é `thread_local`, como o das cenas.
- **Sem `net_poll_event` genérico.** Eventos que o jogo não pode tratar (handshake,
  pong, timeout) são resolvidos dentro da camada C. Subir isso obrigaria cada jogo
  a reimplementar a mesma máquina de estados.
- **Sem NAT traversal, relay ou reconexão automática.** LAN apenas, como o
  relatório que originou isto declara no "fora de escopo".
- **Sem mDNS na ABI C.** A descoberta existe em `giochi-net`, mas serve ao
  launcher Rust: o cliente C recebe o endereço pronto. Ver `docs/REDE.md` §2.4.
- **Sem predição no cliente.** Host-autoritativo puro: o cliente vê a própria
  posição com o atraso do RTT, que em LAN é 1–4 ms.
- **A engine não conhece regra de jogo.** "Onda", "torre", "chefe" e "loja" viajam
  como bytes opacos em `giochi_net_broadcast`.

## 19. Compliance checklist for part IV

| Requisito | Como é verificado |
|---|---|
| `GIOCHI_ABI_VERSION >= 4` (it is 7 today) | `lib.rs::abi_version_matches_contract` |
| `GiochiNetInimigo` = 16 bytes, `GiochiNetSnapshot` = 1040, `GiochiNetInput` = 32, `GiochiNetGlobal` = 1216 | `net.rs::tamanho_das_structs_e_estavel` |
| Handle `0` nunca é válido | `net.rs::handle_zero_nunca_e_valido` |
| `NULL` é recusado sem escrever | `net.rs::argumentos_null_sao_recusados` |
| Papel errado é recusado com mensagem | `net.rs::papel_errado_e_recusado_com_mensagem` |
| `total > escritos` sinaliza truncamento | `net.rs::snapshot_truncado_reporta_total_maior_que_escritos` |
| O broadcast do host chega ao cliente por `giochi_net_poll_global` | `net.rs::broadcast_do_host_chega_ao_cliente_pela_abi` |
| `GIOCHI_NET_AGUARDE` é positivo | `net.rs::codigo_de_espera_nao_e_erro` |
| O header corresponde ao código | `scripts/gen-header.sh --check` no CI |
# Part V — Física 2D (ABI v5)

Aditiva como as anteriores: só símbolos e um tipo opaco novos. Um consumidor escrito
para as partes I–IV compila e corre sem alterações.

## 20. Física

### 20.1 O mundo

```c
typedef struct GiochiPhysicsWorld GiochiPhysicsWorld;

GiochiPhysicsWorld *giochi_physics_world_create(float gravity_x, float gravity_y);
int32_t             giochi_physics_world_destroy(GiochiPhysicsWorld *world);
```

O mundo é um ponteiro opaco, como o motor 3D (ADR-039): a struct por dentro tem um Rapier,
cujo tamanho muda entre versões da dependência e não é assunto do header. **Não é
singleton** — cada `create` devolve um mundo independente — e `destroy(NULL)` devolve
`GIOCHI_ERROR_INVALID_ARGUMENT` em vez de não fazer nada, para que um ponteiro perdido
apareça como erro.

Gravidade não-finita devolve `NULL` e explica em `giochi_get_last_error()`.

### 20.2 Corpos

```c
int32_t  giochi_physics_create_body(GiochiPhysicsWorld *world, uint32_t kind,
                                    float x, float y, float rotation,
                                    uint64_t *out_body);
int32_t  giochi_physics_attach_box(GiochiPhysicsWorld *world, uint64_t body,
                                   float half_width, float half_height,
                                   float friction, float restitution);
int32_t  giochi_physics_apply_impulse(GiochiPhysicsWorld *world, uint64_t body,
                                      float impulse_x, float impulse_y);
int32_t  giochi_physics_destroy_body(GiochiPhysicsWorld *world, uint64_t body);
uint32_t giochi_physics_body_count(GiochiPhysicsWorld *world);
```

`kind`: `0` dinâmico, `1` fixo, `2` cinemático. Qualquer outro valor é
`GIOCHI_ERROR_INVALID_ARGUMENT` — o header documenta os três e um teste C cobre o quarto.

`half_width`/`half_height` são **meias medidas**, como no Rust. Handle `0` nunca é válido,
e destruir duas vezes o mesmo corpo devolve erro (não é idempotente de propósito: um
despawn duplo significa que o jogo perdeu a conta).

### 20.3 Passo e leitura

```c
int32_t giochi_physics_step(GiochiPhysicsWorld *world, float dt);
int32_t giochi_physics_get_position(GiochiPhysicsWorld *world, uint64_t body,
                                    float *out_x, float *out_y);
```

`step` devolve **`0` em sucesso**, como todas as funções falíveis da ABI. O número de
passos de integração que o acumulador correu (0–4) não é exposto: um valor positivo
quebraria "0 significa sucesso", que é a convenção em que o header inteiro assenta.

O mundo integra a 60 Hz fixos: `dt` de 1/30 corre dois passos, e um travamento de 2 s
corre no máximo 4 e descarta o resto.

### 20.4 O que a parte V deliberadamente não tem

- **Não é singleton.** Ao contrário do motor 2D, dois mundos coexistem. Não há
  `giochi_physics_current()`: um programa C que queira um mundo guarda o ponteiro.
- **Sem collider que não seja caixa.** Círculo e cápsula existem em Rust; a ABI expõe a
  caixa, que é o que um teste de fumo e um jogo de plataforma precisam. Alargar é aditivo.
- **Sem contactos nem raycast.** Os dois estão em Rust (`docs/PHYSICS.md`); expô-los exige
  decidir como um `Vec` de eventos atravessa a fronteira, o que é a mesma conversa do
  `GiochiNetSnapshot` (parte IV) e não foi feita nesta passagem.
- **Sem física 3D.** Exigiria um segundo conjunto de símbolos e de tipos; as fases 19–24
  não o pediram à ABI.

### 20.5 Checklist de conformidade da parte V

| Requisito | Como é verificado |
|---|---|
| `GIOCHI_ABI_VERSION >= 5` (it is 7 today) | `lib.rs::abi_version_matches_contract` |
| O header declara a parte V | `scripts/gen-header.sh --check` |
| `NULL` é recusado sem crash | `c_smoke.c` (física, secção final) e `python_smoke.py` |
| Um corpo dinâmico cai e assenta | `c_smoke.c` e `python_smoke.py` (posição final) |
| Handle inválido devolve erro | `c_smoke.c` (`get_position` com handle 999999) |
| `kind` desconhecido é recusado | `c_smoke.c` (`kind == 7`) |
| `step` devolve 0, não a contagem | `c_smoke.c` (`CHECK_CODE` no passo) |

# Partes VI–IX — Partículas, animação, consola e hot reload (ABI v6)

Todas aditivas. A regra que vale para as quatro: **os símbolos existem em qualquer
build**. A consola precisa de `devtools` e o hot reload de `hot_reload`; sem a feature, a
função devolve `GIOCHI_ERROR_UNSUPPORTED` e explica em `giochi_get_last_error()` como
recompilar. O header é um contrato e não pode mudar com as features de quem compilou o
`.so` — um `dlsym` que falha é pior do que um erro com mensagem.

Cada função gated é **uma** definição com o `#[cfg]` *dentro* do corpo. Duas definições
`#[cfg]`-adas produzem duas declarações no header, porque o cbindgen não avalia `cfg`; foi
o que aconteceu na primeira tentativa e o `giochi.h` passou a declarar
`giochi_console_execute` duas vezes.

## 21. Partículas

```c
uint64_t giochi_particles_create(GiochiTexture texture, uint32_t capacity,
                                 const GiochiParticleConfig *config);
int32_t  giochi_particles_emit(uint64_t handle, float x, float y, uint32_t count);
int32_t  giochi_particles_update(uint64_t handle, float dt);
int32_t  giochi_particles_draw(uint64_t handle);
uint32_t giochi_particles_alive(uint64_t handle);
int32_t  giochi_particles_destroy(uint64_t handle);
int32_t  giochi_particles_default_config(GiochiParticleConfig *out_config);
```

`capacity == 0` usa o padrão de 5 000. `config` é copiada; `NULL` usa o emissor padrão.
`emit` devolve **quantas partículas nasceram** — o pool limita à capacidade, e emitir num
pool cheio devolve `0` sem ser erro. `draw` só é válido no callback de `render`.

`GiochiParticleConfig` espelha `ParticleConfig` campo a campo; é um tipo próprio para o
header não depender dos internos do engine.

## 22. Animação

```c
uint64_t giochi_animator_create(GiochiTexture texture, float frame_width,
                                float frame_height, uint32_t frame_count,
                                float frame_duration, uint32_t mode);
int32_t  giochi_animator_update(uint64_t handle, float dt);
int32_t  giochi_animator_draw(uint64_t handle, float x, float y,
                              float width, float height);
int32_t  giochi_animator_current_frame(uint64_t handle);
int32_t  giochi_animator_reset(uint64_t handle);
int32_t  giochi_animator_play(uint64_t handle);
int32_t  giochi_animator_pause(uint64_t handle);
int32_t  giochi_animator_finished(uint64_t handle);
int32_t  giochi_animator_destroy(uint64_t handle);
```

`mode`: `0` toca uma vez e para, `1` repete, `2` vai e volta sem repetir os extremos.
Cobre a faixa horizontal de uma textura — o spritesheet simples. `current_frame` devolve
`-1` para um handle inválido; `finished` só é `1` num modo de uma vez que chegou ao fim.

## 23. Consola

```c
int32_t giochi_console_execute(const char *line);
int32_t giochi_console_output_count(void);
int32_t giochi_console_output_line(int32_t index, char *buffer,
                                   size_t capacity, size_t *out_len);
int32_t giochi_console_clear(void);
```

`execute` corre a linha como se tivesse sido escrita na consola. A saída vai para o
scrollback, porque C não tem `Vec<String>`: `output_count` diz quantas linhas existem e
`output_line` copia uma para um buffer do chamador, com `capacity` a incluir o NUL e
`out_len` a receber os bytes escritos (uma linha maior é truncada, e `out_len` é o que
permite detectar isso).

## 24. Hot reload

```c
int32_t giochi_hot_reload_enable(const char *path);
int32_t giochi_hot_reload_disable(void);
int32_t giochi_hot_reload_is_enabled(void);
int32_t giochi_hot_reload_poll(void);
```

`enable` devolve o número de caminhos observados (`>= 1`) em sucesso. `poll` drena as
mudanças pendentes e devolve quantas foram aplicadas: chame-o uma vez por frame, antes do
`update`, para a recarga cair numa fronteira de frame em vez de a meio de um.

## 25. Checklist de conformidade das partes VI–IX

| Requisito | Como é verificado |
|---|---|
| `GIOCHI_ABI_VERSION == 7` (current) | `lib.rs::abi_version_matches_contract` |
| `giochi_particles_*` / `giochi_animator_*` existem e recusam handles inválidos | `c_smoke.c`, `python_smoke.py` |
| `GiochiParticleConfig` é copiável e o default é válido | `giochi_particles_default_config` nos dois testes |
| Consola e hot reload existem com e sem feature | `scripts/ffi-smoke.sh` corre os dois builds |
| Um build sem a feature devolve `UNSUPPORTED` e explica | `c_smoke.c` (verifica a mensagem) e `python_smoke.py` |
| Sem declarações duplicadas | `scripts/gen-header.sh --check` |
