# Running on a Linux console with KMSDRM

GIOCHI-ENGINE's production target is a Linux box that boots straight into the game:
no X11, no Wayland, no compositor. SDL2's `kmsdrm` video driver talks to
DRM/KMS directly, which is exactly what a console needs.

---

## 1. How the driver is chosen

The engine never guesses twice. `Platform::new` negotiates once:

| Situation | Result |
|---|---|
| `SDL_VIDEODRIVER` set by the operator | Used verbatim. Never replaced, never retried. A failure is a hard error. |
| `SDL_VIDEODRIVER` unset | The engine sets it to `kmsdrm` and tries. |
| Engine-selected `kmsdrm` fails | A warning, the variable is unset, and SDL's default desktop driver is retried. |
| That also fails | `GiochiError::Platform` with the driver name, SDL's message, the DRM devices present and the relevant hints. |

`Platform::video_driver_choice()` reports which of these happened
(`Explicit`, `AutoKmsdrm`, `AutoFallback`), and the resolved driver is available
from `video_driver_name()`.

**Production builds should pin the driver** so a missing DRM device fails loudly
instead of quietly running on a fallback:

```bash
SDL_VIDEODRIVER=kmsdrm ./giochi-demo
```

---

## 2. Environment hints SDL2 honours

| Variable | Purpose |
|---|---|
| `SDL_VIDEODRIVER=kmsdrm` | Select the KMSDRM backend explicitly. |
| `SDL_KMSDRM_REQUIRE_DRM_MASTER=1` | Require DRM master. Needed when the engine owns the console and must page-flip. On a desktop session that already holds master, this makes the backend fail — which is useful in production and annoying in development. |
| `SDL_KMSDRM_DEVICE_INDEX=<n>` | Pick `/dev/dri/cardN` when the machine has more than one DRM device (common on ARM SBCs with a separate HDMI controller). |
| `SDL_VIDEO_EGL_DRIVER` | EGL driver name (e.g. `libEGL.so.1`), if the vendor ships a specific one. |
| `SDL_VIDEO_GL_DRIVER` | GL/GLES library used for the EGL context (e.g. `libGLESv2.so.2`). |

These names are exported as constants from `giochi_engine::platform::sdl`
(`HINT_KMSDRM_REQUIRE_DRM_MASTER`, `HINT_KMSDRM_DEVICE_INDEX`,
`HINT_VIDEO_EGL_DRIVER`, `HINT_VIDEO_GL_DRIVER`, `KMSDRM_VIDEO_DRIVER`,
`SDL_VIDEODRIVER_ENV`), so a launcher does not have to hardcode strings.

---

## 3. Permissions

The process must be able to open the DRM device and the render node:

```bash
ls -l /dev/dri
# crw-rw----+ 1 root video  226,   1 card0
# crw-rw----+ 1 root render 226, 128 renderD128

sudo usermod -aG video,render "$USER"
# log out and back in for the group change to take effect
```

Check with `id` that both groups are present. On a locked-down console image, a
udev rule granting the game user access to the card node is the usual alternative
— but check that the image *has* a device manager first: the R35S class runs
devtmpfs alone, with no `mdev` and no `eudev`, so there is nothing to apply a rule
(see [REQUISITOS-IMAGEM.md](REQUISITOS-IMAGEM.md) §3.6).

If the backend cannot open the device, the engine's error message names the
devices that *are* present, which distinguishes "no permission" from "no device".

---

## 4. Typical failure messages, and what they mean

**`kmsdrm not available`**

SDL2 was built without the KMSDRM backend. The bundled SDL2 in this repository is
configured with `SDL_KMSDRM=ON` (verify with
`grep SDL_KMSDRM target/<triple>/debug/build/sdl2-sys-*/out/build/CMakeCache.txt`).
If you build against a system SDL2, install `libdrm-dev`, `libgbm-dev` and
`libegl1-mesa-dev` before building it.

**`/dev/dri is not accessible (Permission denied)`**

Group membership, as in §3.

**`DRM devices found in /dev/dri: ... If another process holds DRM master`**

Another process owns the console: a desktop session, or — on a shipped console — the
launcher that booted it, which holds `/dev/dri/card0` open for its whole life (see
§8.1 for how to find it). Either stop it, switch to a virtual console
(`Ctrl+Alt+F3`), or unset `SDL_KMSDRM_REQUIRE_DRM_MASTER` while developing.

**`failed to initialise the SDL2 video subsystem: No available video device`**

Nothing matched: no DRM, no X11, no Wayland. In a container, mount `/dev/dri` and
grant `--device /dev/dri`.

---

## 5. Runtime libraries on the target

`SDL_KMSDRM_SHARED=ON` makes the bundled SDL2 `dlopen` its GPU support at runtime,
which is why the cross build links without ARM64 copies of those libraries. The
target root filesystem must therefore provide:

* `libdrm.so.2`
* `libgbm.so.1`
* `libEGL.so.1`
* `libGLESv2.so.2` (or whatever `SDL_VIDEO_GL_DRIVER` names)

The SDL2 satellites are **not** bundled — they are linked against at build time
(see [CROSS_COMPILE.md](CROSS_COMPILE.md)) and must be present at run time in the
same ABI versions:

* `libSDL2_image-2.0.so.0`
* `libSDL2_mixer-2.0.so.0`
* `libSDL2_ttf-2.0.so.0`

plus their own dependencies (`libpng16`, `libjpeg`, `libtiff`, `libwebp`,
`libfreetype`, `libharfbuzz`, `libvorbisfile`, `libmodplug`, `libmpg123`,
`libopusfile`, `libfluidsynth`, …). `ldd` on the built binary lists the exact set.

A minimal console image should also ship ALSA (`libasound.so.2`) for the mixer; a
missing sound stack is not fatal — the engine starts in silent mode.

---

## 6. Frame pacing on a console

KMSDRM page-flips on vblank, so the display rate is whatever the panel runs at
(typically 60 Hz). The engine's fixed timestep is independent of that:

* `Engine::new` derives the fixed step from `EngineConfig::target_fps` (60 by
  default), so a 50 Hz panel still simulates at 60 Hz;
* `RenderContext::with_vsync(window, true)` is what the engine uses by default; the
  `vsync` field of `EngineConfig` controls it;
* the loop sleeps only the remainder of the frame budget
  (`GameLoop::sleep_ms`), so a vsync-blocked `present` does not double-sleep.

On a console the practical result is one `present` per vblank and a stable 60 Hz
simulation, which is the configuration `mini_game` and the demo were validated with.

---

## 7. Quick verification recipe

On the console itself:

```bash
# 1. The device is there and readable
ls -l /dev/dri

# 2. SDL sees the backend (fails loudly if not)
SDL_VIDEODRIVER=kmsdrm ./giochi-demo --frames 60

# 3. The engine reports the driver it actually used
RUST_LOG=info SDL_VIDEODRIVER=kmsdrm ./giochi-demo --verify
```

`--verify` runs a single frame through the full `Engine` pipeline and prints the
live texture and sound counts plus whether audio is available, which is the fastest
way to confirm that a deployment is wired correctly.

---

## 8. Measured on real hardware

Everything below was observed on a **Rockchip PX30** handheld (Buildroot 2024.02,
kernel 6.12, aarch64, 640x480 DSI panel, glibc 2.38, no X11 and no Wayland). Each
item cost time to diagnose and none is predictable from the sections above.

### 8.1 A shipped console already holds DRM master

The device boots into its own launcher, which keeps `/dev/dri/card0` and
`renderD128` open for its whole life. `kmsdrm` then fails with the "another process
holds DRM master" message from §4, even though nothing resembling a desktop session
is running — so that message does **not** only mean "stop your X server".

Find the holder without `fuser` (BusyBox images often lack it):

```bash
for p in /proc/[0-9]*; do for f in $p/fd/*; do
    case "$(readlink "$f" 2>/dev/null)" in /dev/dri/*) echo "${p#/proc/} $(cat $p/comm)";; esac
done; done | sort -u
```

On our image `giochi-init` restarts the launcher within a second, so releasing the
console for a test needs a wider window than killing it. Making the launcher
non-executable is what the supervisor honours (`[ -x "$LAUNCHER" ] ||` falls into a
wait loop that polls every `LAUNCHER_WAIT` seconds, 30 by default).

Three details of that recipe are counter-intuitive, and each one cost a failed run:

**`chmod -x` is not enough on this image.** BusyBox applies the umask to a symbolic
mode, and the image runs with `umask 0077`, so `chmod -x` produced `-rw-r-xr-x` —
still executable, and since everything runs as `root` the supervisor's `[ -x ]` stayed
true and it respawned the launcher mid-test. Use an explicit mode and verify it:

```bash
chmod 0644 /opt/giochi/apps/launcher/bin/giochi-launcher
[ -x /opt/giochi/apps/launcher/bin/giochi-launcher ] && echo "still executable"
```

**Do not kill `giochi-init` to release the console.** `/etc/inittab` registers it as
`::respawn:/usr/bin/giochi-init`, so a kill only makes BusyBox start a fresh copy. A
supervisor that was blocked in `"$LAUNCHER"` leaves its launcher child orphaned
(`PPid: 1`) and that orphan keeps DRM master, so the sequence "kill init, kill
launcher, kill init again" chases its own tail. Killing the launcher once is enough:
the supervisor classifies exit status 143 (SIGTERM) as a deliberate exit, zeroes its
crash quota and goes to wait for the launcher to reappear.

**SIGTERM to the launcher usually works but is not guaranteed.** Its `SigCgt` includes
signal 15, and on the same unit it sometimes exited on TERM and sometimes ignored it.
Give it a grace period and then escalate to SIGKILL; one KILL is one of the
supervisor's five crashes, which is well inside tolerance.

The whole sequence, measured to leave the screen free:

```bash
chmod 0644 /opt/giochi/apps/launcher/bin/giochi-launcher
kill -TERM <launcher-pid>     # wait; if /dev/dri is still held, kill -KILL it
# ... run the engine against /dev/dri/card0 ...
chmod 0755 /opt/giochi/apps/launcher/bin/giochi-launcher
rm -f /run/giochi/launcher-parado
# the supervisor's own poll brings the launcher back within LAUNCHER_WAIT
```

`scripts/hardware-check.sh` does exactly this and confirms success by checking that
something holds `card0` again — a restore that only re-enables the file without
verifying the holder is how a script reports success on a dead screen.

**The trap: a broken test binary can leave the console dead.** The supervisor gives
up after `RESTART_MAX=5` failures inside `RESTART_WINDOW=60` seconds, and then parks
in `while :; do sleep 3600; done` — it stays alive (the kernel needs an init) but
never starts the launcher again. The screen goes black and no amount of rebooting
the *app* helps. Deploying a test binary that crashes on startup five times will do
exactly this. Recovery is a fresh `kill -TERM` on `giochi-init`, which re-enters
`main` with a fresh quota. Leave a marker when this happens rather than guessing
later — on failure the supervisor writes `quedas_repetidas` into `$PARADA_FILE`.

### 8.2 The driver name is `KMSDRM`, in capitals

SDL2's bootstrap for this backend is registered as `"KMSDRM"`, while `x11` and
`wayland` are lower case. `strcmp(driver, "kmsdrm") == 0` therefore never matches on
a console, and the mistake is invisible on a desktop. Compare case-insensitively;
`giochi_engine_video_driver()`, `app:video_driver()` and `Engine::video_driver_name`
all return SDL's own spelling.

### 8.3 KMSDRM is fullscreen-only: the requested size is ignored

Asking for 1280x720 on a 640x480 panel **opens 640x480**. There is no window manager
to negotiate a window size and no scaling. Consequences:

* `giochi_render_size` / `RenderContext::size()` return the real drawable, which is
  the panel mode, not `EngineConfig::width/height`;
* the engine logs both when they differ
  (`requested 1280x720, backend opened 640x480`), because a scene laid out for the
  configured size is silently cropped otherwise;
* a screenshot taken with `--quadro` is the panel's size, not the configured one.

Design scenes against the reported size. Do not assume the configured size survives.

### 8.4 `libSDL2_image` may be built without any external codec

On this image `libSDL2_image` links only `libSDL2`, `libm` and `libc`: PNG and JPG
are compiled as "not supported" stubs, and `IMG_Init(PNG)` fails. Because
`IMG_Init` fails when *any* requested flag is unavailable, the engine used to
declare the whole subsystem dead — even though BMP, TGA, PNM and QOI need no flags
and kept working. Since ADR-034 the subsystem is opened with no flags and each
optional decoder is probed separately, so this target logs a warning and still
decodes BMP.

Check what an image actually has before blaming the engine:

```bash
objdump -p /usr/lib/libSDL2_image-2.0.so.0 | grep NEEDED   # no libpng/libjpeg = no PNG/JPG
```

Ship BMP assets to such a target, or rebuild `libSDL2_image` with `libpng`.

The repository does the former without giving up PNG on capable builds: every
asset under `assets/` is committed twice, `player.png` **and** `player.bmp`, and the
demo, the Lua example and both ABI smoke tests try the PNG first and fall back to the
BMP when the decoder is missing. `scripts/png-to-bmp.py` regenerates the twins (the
pixels are identical, so nothing looks different on a desktop), `--check` fails the
gate when one drifts, and `giochi-engine/tests/asset_formats.rs` decodes both through
SDL. Before this, a plain checkout of the repository could not run its own demo on
this device at all — only a hand-converted BMP renamed to `.png` worked.

### 8.5 Numbers from that run

Measured with the release ARM64 build described in
[CROSS_COMPILE.md](CROSS_COMPILE.md), 640x480 panel, vsync off and the default
60 Hz timestep:

| Measurement | Result |
| --- | --- |
| `giochi-demo --frames 300` | 59.4 fps, 303 steps |
| `giochi-demo lua mini_game.lua --auto --frames 1200` | 59.5 fps, 16 points, 0 live textures |
| Resident memory (`VmRSS`) | 21.9 MB (`VmPeak` 181 MB) |
| C ABI consumer (`c_smoke`) | `OK (abi 1, engine 0.1.x)` |
| Audio | available (ALSA, `/dev/snd/pcmC0D0p`) |

The texture count returning to zero after a 1200-frame game is the leak check: the
Lua binding frees textures on `Drop`, and the registry reports nothing left behind.

### 8.6 Repeating the run without the archaeology

`scripts/hardware-check.sh` performs everything §8.1–§8.5 describes, in the order
that actually works, and restores the console afterwards even on Ctrl-C or on a
failure:

```bash
scripts/hardware-check.sh --host root@10.55.0.2 --sysroot /tmp/r35s-sysroot

### What an R35S actually provides (measured 2026-11-13)

| Item | Value |
|---|---|
| Board / CPU | RK3326, Cortex-A35 (`CPU part 0xd04`), 4 cores, 964 MB |
| GPU / driver | Mali-G31, Panfrost/Mesa, **GLES 2.0** |
| Panel | 640x480; KMSDRM ignores the requested window size (ADR-035) |
| SDL2 | 2.28.5 — **KMSDRM only**, no `dummy` and no `offscreen` video driver |
| glibc | 2.38 |
| SDL2_image / mixer / ttf | 2.8.2 / 2.6.3 / 2.22.0 |
| Input | `r36s_Gamepad` on `/dev/input/event2`; SDL sees it as a **mapped controller**, 4 axes / 17 buttons, with no `libudev` on the image |
| Audio | `rk817_int`, opens at 48 kHz stereo (`SDL_OpenAudioDevice` succeeded) |
| Network | `usb0` at 10.55.0.2/24, **no default route**; multicast works, so mDNS works |
| Thermal | `soc-thermal` 70–73 °C and `gpu-thermal` 69–71 °C at idle, against a passive trip point of 70 °C |
| Tools | bash, `timeout`, `fuser`, `nc`, `tar`; **no** `ldd`, `python3`, `socat` |

The full list of what the image must provide — what already exists, what is missing,
and the command that verifies each line — is [REQUISITOS-IMAGEM.md](REQUISITOS-IMAGEM.md).

Two consequences worth knowing before writing a test for this class of device:

* **`SDL_VIDEODRIVER=offscreen` silently skips everything.** The integration tests now
  honour an existing value (`tests/common::set_headless_driver`), so run them here with
  `SDL_VIDEODRIVER=kmsdrm` after freeing the console — otherwise every 3D test returns
  "skipped" and the suite still reports `ok`.
* **The `cargo test` harness does not start.** libtest references
  `pidfd_spawnp@GLIBC_2.39` (weak, from std's process module) and glibc here is 2.38, so
  the binary aborts with "version `GLIBC_2.39' not found". Validate on the device with
  plain binaries: `giochi-net/examples/loopback_smoke`, `cube_demo --texture`,
  `model_viewer`, and the C consumers — which is what `hardware-check.sh` runs.
```

It cross-builds, deploys to `/opt/giochi`, frees DRM by parking the launcher,
runs the demo, a frame capture, the Lua reference game and the C consumer, brings
the captured frame back for inspection, prints the battery, and then re-enables the
launcher and confirms the console came back. Use `--skip-build` to reuse an existing
`target/aarch64-unknown-linux-gnu/release`, and `--skip-c-smoke` when no
`aarch64-linux-gnu-gcc` is available.

Every remote snippet sticks to busybox `sh`/`awk`/`ps`/`readlink`, even though this
image has `/bin/bash`, `timeout` and `fuser`: the restriction costs nothing and keeps
the script runnable on an image built without them. What is genuinely absent is
`python3`, `ldd` and `socat` — the first two are listed in
[REQUISITOS-IMAGEM.md](REQUISITOS-IMAGEM.md) as worth adding.

### 8.7 The BMP fallback is not a theory

A second run on the same unit checked which asset variant actually loads, with the
demo logging at `debug`:

```text
DEBUG giochi_demo] textura 'player.png' indisponível: asset error: failed to load
                   texture 'assets/player.png': Unsupported image format
DEBUG giochi_demo] textura carregada: player.bmp
```

So on this image the PNG is genuinely undecodable and the committed BMP twin
(ADR-036) is what keeps the demo running — including from the release tarball, whose
`assets/` ships both files.

### 8.8 GLES: asking for 2.0 does not give you 2.0

The 3D path (phases 9–14) creates a GLES context through SDL2. On this unit — Mali-G31
with Panfrost, Mesa 24.0.0 — setting `SDL_GL_CONTEXT_MAJOR_VERSION=2` produced an
`OpenGL ES 3.1` context anyway:

```text
$ GIOCHI_GL_VERSION=2 RUST_LOG=debug ./cube_demo --frames 2
DEBUG giochi_engine_3d::context::gl_context] driver reports GL_VERSION=OpenGL ES 3.1 Mesa 24.0.0
INFO  giochi_engine_3d::context::gl_context] GLES 2 context on Mali-G31 (Panfrost) (Mesa)
```

SDL2's KMSDRM path honours the profile request but not the version request on this
driver. That is fine as long as the engine reports what the *caller asked for* rather
than what the driver volunteered: `supports_gles3()` is a promise about what a caller
may assume, so a game that asked for the GLES 2.0 floor must keep getting floor
behaviour even when the driver offers more. Reporting the driver's answer instead would
let a 3.0-only code path activate on a request that explicitly excluded it.

The measured numbers on this unit, with the fix in place:

| Run | Result |
| --- | --- |
| `./cube_demo --frames 300` (default, GLES 2) | `GLES 2 on Mali-G31`, 300 frames, no GL error |
| `GIOCHI_GL_VERSION=3 ./cube_demo --frames 300` | `GLES 3 on Mali-G31`, 300 frames, no GL error |
| `./cube_demo --frames 1200` | 20.57 s wall = **58.3 fps** |

`libEGL`, `libGLESv2` and `libgbm` are all present on this image, so the 3D path works
without any change to the system. That is not true of every Buildroot image — see the
checklist in §8.9.

### 8.9 The device is ready for 3D

`libEGL.so.1`, `libGLESv2.so.2` and `libgbm.so.1` are all present, and Panfrost drives
the Mali-G31. No system change is needed for the 3D crate. The gaps that do exist are
the ones already listed for 2D: `libSDL2_image` has no PNG/JPEG decoder, and the
sysroot has no libc headers.

### 8.10 The 3D pipeline on this unit

Measured on the PX30 (Mali-G31/Panfrost, Mesa 24.0.0) after phase 11:

| Check | Result |
| --- | --- |
| `cube_demo --frames 300`, GLES 2 default | 300 frames, no GL error, VAO available |
| `GIOCHI_FORCE_NO_VAO=1 --frames 300` | 300 frames, no GL error, per-draw attribute path |
| `GIOCHI_GL_VERSION=3 --frames 200` | GLES 3, 200 frames, no GL error |
| `--frames 1200` | 21 s = **57.1 fps** |
| `--quadro` on the device | BMP 640x480; cube 209x209 px, 43 162 lit pixels, centred at (322,238) against a panel centre of (320,240) |
| `--obj` | 3-vertex OBJ loaded, no GL error; a missing file reports `asset error: OBJ file does not exist` |
| Resident memory | 19.9 MB (`VmPeak` 180 MB) |

Two things this confirms that a desktop cannot:

* the no-VAO fallback is the path this class of device may use, and it works here
  (`vertex array object: no (fallback path)` in the log);
* the cube lands **centred on a 4:3 panel**, which is only true if the camera took its
  aspect from the real drawable (ADR-035) instead of assuming 16:9.

An operational note: this unit's rootfs does not survive a power cut. After the battery
died, `/opt/giochi` was empty and the SSH `authorized_keys` were gone, so the deploy has
to be rebuilt after every reset.

---

## 9. A portrait panel that the user reads landscape: the x55

Measured on 2026-11-18 on a **Powkiddy x55** (RK3566, Cortex-A55, Mali-G52 r1/Panfrost,
Buildroot 2025.02, glibc 2.41, 1 967 MB).

Its panel's native mode is **720×1280 portrait**, and the console is used landscape:

```text
$ head -1 /sys/class/drm/card0-DSI-1/modes
720x1280
$ cat /sys/class/graphics/fbcon/rotate
3
$ cat /proc/cmdline
... fbcon=rotate:3
```

`fbcon=rotate:3` turns the *console text*; it does not turn an application's output. A
KMS/GBM app that draws an upright image into the 720×1280 buffer therefore appears
**rotated on the physical screen**, because the panel is mounted turned.

> **Amendment 2026-12-13 — the image of 2026-12-05 turns the picture in SDL2.** The
> `GIOCHI-SYSTEM` image carries `buildroot-external/patches/sdl2/0001-kmsdrm-rotacao-do-painel.patch`
> (commit `b4f2244`), which reads the DRM connector's `panel orientation` property and
> presents the frame rotated inside `SwapWindow`. Measured on the x55 with image `1263fc6`:
>
> ```text
> INFO: KMSDRM: painel 'Left Side Up' -> apresentar girado 270 graus
> INFO: KMSDRM: apresentando em 1280x720 (o painel e' 720x1280)
> ```
>
> On that image the engine drawing upright is **correct**, and the console is no longer
> sideways. The two options below therefore apply only to an image **without** the patch;
> keeping this section is how the two are told apart. `panel_rotation()` is now diagnostic
> rather than a to-do: `RotationReport::decide` compares the declared angle with the mode the
> toolkit actually delivered, and `Platform::new` logs `info` when the toolkit rotated and
> `warn` only when the delivered mode is still portrait — the unconditional warning was
> issue #26, an alarm pointing at a defect that no longer existed.

The launcher solves this by rotating its own drawing and taking the angle from the system
rather than from a device name (`GIOCHI-APP/app/launcher-star-dust/crates/ui-sdl/src/draw.rs`:
"a app que carrega *o X55 precisa de anti-horário* fica errado na primeira revisão de
hardware"). Any GIOCHI app on this unit has to do the same.

**What this engine did before the 2026-12-05 image: it read the angle and logged it, and
did not turn the picture.** `giochi_engine::platform::panel_rotation()` (and its pure helper
`PanelRotation::from_fbcon`) reads `/sys/class/graphics/fbcon/rotate` and returns the rotation
an application must apply, with the x55 mapping fixed by test (`3` →
`QuarterTurnCcw`, measured against the launcher's "precisa de anti-horário" note). `Platform::new`
logs it once when the driver is KMSDRM, so a sideways game has a diagnosis instead of a
mystery. The renderer still draws into the drawable in its own orientation, so a game on the
x55 is 90° off. The engine's 3D path does handle the *aspect* correctly — `720×1280` produces
a tall, narrow view and the 3D HUD lays itself out in the portrait corners — so the picture is
internally consistent; it is the whole picture that is turned.

The remaining half belonged in the presentation pass — phase 45/46 work, now done by the
patched SDL2 on the images that carry it. For an image without it, the two candidates are
still: either

1. let `RenderContext3D` render into a rotated target and blit it turned (one extra pass,
   the infrastructure already exists in `render3d::upscale`), or
2. if the primary plane advertises `rotation`, set it — hardware rotation costs nothing,
   but not every DSI panel supports it, which is why option 1 has to exist too.

On an image without the SDL2 patch, a game run directly on the x55 by KMSDRM is playable
and fast but sideways; on the 2026-12-05 image and later it is upright. Everything else
measured fine — see `PROGRESS.md` §"Salto C", the second-SoC table.
