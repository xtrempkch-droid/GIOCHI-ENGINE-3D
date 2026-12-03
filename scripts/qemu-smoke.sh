#!/usr/bin/env bash
# Runs the aarch64 binaries under QEMU without a display.
#
# This is the smoke test `cross-compile.yml` was missing: `cargo check` proves the
# target compiles, and `build-aarch64.sh` proves the linker produced an AArch64 ELF, but
# neither proves the binary starts, finds its GL/audio backend and draws a frame. A
# regression in the dynamic loader, a glibc symbol or a missing driver shows up here.
#
# The 2D demo runs on `SDL_VIDEODRIVER=dummy`; the 3D binaries need `offscreen`, which is
# SDL's EGL driver with no window. QEMU's user-mode loader needs an ARM64 root for the
# dynamic loader and the Mesa/GL libraries (`libegl-mesa0:arm64`,
# `libgl1-mesa-dri:arm64`). `scripts/install-arm64-deps.sh` puts all of that into the
# sysroot it extracts, so `QEMU_SYSROOT` can be that one directory — and it defaults to
# `CROSS_SYSROOT`, which the workflow already exports for the build.
#
# Usage:
#   scripts/qemu-smoke.sh                       # debug binaries already built
#   scripts/qemu-smoke.sh --release --skip-build
#   scripts/qemu-smoke.sh --build --release     # builds first
#   scripts/qemu-smoke.sh --frames 10
#
# A machine without QEMU skips with status 0 and says so. The CI job installs QEMU and
# runs the same script, so a local skip cannot hide a broken CI run.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

target=aarch64-unknown-linux-gnu
profile=debug
frames=30
skip_build=1

usage() {
    cat <<'USAGE'
Run the aarch64 binaries under QEMU with no display.

  --release       use target/<target>/release instead of debug
  --build         build the workspace (and examples) first
  --skip-build    assume the binaries exist (default)
  --frames N      frames for each run (default 30)
  -h, --help      this text
USAGE
}

die() {
    echo "error: $*" >&2
    exit 1
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --release) profile=release; shift ;;
        --build) skip_build=0; shift ;;
        --skip-build) skip_build=1; shift ;;
        --frames) frames="${2:-}"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown option: $1 (try --help)" ;;
    esac
done
[[ "$frames" =~ ^[1-9][0-9]*$ ]] || die "--frames must be a positive number, got '$frames'"

qemu="$(command -v qemu-aarch64-static || command -v qemu-aarch64 || true)"
if [[ -z "$qemu" ]]; then
    echo "skipped: qemu-aarch64(-static) is not installed; install qemu-user-static to run this"
    exit 0
fi

if [[ "$skip_build" == "0" ]]; then
    build_args=(--workspace --examples)
    [[ "$profile" == "release" ]] && build_args+=(--release)
    ./scripts/build-aarch64.sh "${build_args[@]}"
fi

target_dir="${CARGO_TARGET_DIR:-$repo_root/target}/$target/$profile"
[[ -d "$target_dir" ]] || die "$target_dir does not exist; run with --build"

# QEMU's `-L` is the guest root. On a Debian/Ubuntu runner with multiarch packages the
# loader sits at `/lib/ld-linux-aarch64.so.1` and the libraries at
# `/lib/aarch64-linux-gnu`, so the host root is already the right prefix. This workflow
# does *not* install arm64 packages (their maintainer scripts cannot run on the host),
# so the root is the extracted sysroot: `QEMU_SYSROOT`, defaulting to `CROSS_SYSROOT`.
qemu_args=()
qemu_root="${QEMU_SYSROOT:-${CROSS_SYSROOT:-}}"
if [[ -n "$qemu_root" ]]; then
    [[ -d "$qemu_root" ]] || die "QEMU_SYSROOT/CROSS_SYSROOT=$qemu_root does not exist"
    qemu_args+=(-L "$qemu_root")
fi

# Software Mesa is the only GL available under user-mode QEMU. `GIOCHI_AUDIO=silent`
# keeps a missing /dev/snd from turning a frame check into an audio failure.
export LIBGL_ALWAYS_SOFTWARE=1
export GALLIUM_DRIVER=llvmpipe
export GIOCHI_AUDIO=silent
export SDL_AUDIODRIVER=dummy

run_capture() {
    local name="$1" driver="$2" binary="$3"
    shift 3
    [[ -x "$binary" ]] || die "$binary is missing; run with --build"
    echo "==> $name ($driver)" >&2
    local log
    log="$(mktemp)"
    if ! SDL_VIDEODRIVER="$driver" timeout 180 "$qemu" "${qemu_args[@]}" "$binary" "$@" \
        >"$log" 2>&1; then
        cat "$log" >&2
        rm -f "$log"
        die "$name exited non-zero"
    fi
    sed -e 's/^/  /' "$log" >&2
    printf '%s' "$log"
}

# 1. The 2D demo with the dummy video driver: it proves the loader, SDL2, the asset
#    reader and the scene loop. `--frames` makes it terminate.
demo_log="$(run_capture "giochi-demo" dummy "$target_dir/giochi-demo" --frames "$frames")"
grep -q "encerrado:" "$demo_log" || die "giochi-demo did not report its frame count"
rm -f "$demo_log"

# 2. The 3D renderer with the EGL offscreen driver, through the racer (the largest 3D
#    consumer) and gpu_info (which fails on a software renderer unless allowed).
racer_log="$(run_capture "giochi-racer" offscreen "$target_dir/giochi-racer" \
    --frames "$frames" --auto)"
grep -q "frame(s) in" "$racer_log" || die "giochi-racer did not report its frame count"
rm -f "$racer_log"

gpu_log="$(run_capture "gpu_info" offscreen "$target_dir/examples/gpu_info" --allow-software)"
grep -q "GL_RENDERER" "$gpu_log" || die "gpu_info did not print GL_RENDERER"
rm -f "$gpu_log"

echo
echo "qemu aarch64 smoke OK ($frames frames each)"
