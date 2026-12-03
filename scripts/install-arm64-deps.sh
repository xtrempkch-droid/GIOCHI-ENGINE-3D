#!/usr/bin/env bash
# Install the ARM64 build dependencies for cross-compiling the workspace.
#
# Two things are needed that `bundled` does not provide:
#
#   1. The ARM64 SDL2 libraries. `bundled` builds *core* SDL2 from source, but the
#      `image`, `mixer` and `ttf` features link the **system** SDL2_image,
#      SDL2_mixer and SDL2_ttf. For a cross build those must exist for aarch64.
#   2. The ARM64 cross toolchain (`aarch64-linux-gnu-gcc`).
#
# # Why this extracts instead of installing
#
# The previous version ran `apt-get install libsdl2-*:arm64` on the runner. That
# registers arm64 packages in the runner's own dpkg database, and it fails in two
# measured ways:
#
#   * on a runner that already has its own amd64 packages, apt answers
#     `E: Unable to correct problems, you have held broken packages` (cross-compile job
#     47069509690, 2026-12-03) — a conflict between the runner's state and the arm64
#     index, not a missing package;
#   * on a clean image it gets further and then dies running the *arm64* postinst on an
#     x86_64 core: `/var/lib/dpkg/info/python3.12-minimal.postinst: /usr/bin/python3.12:
#     Exec format error`.
#
# Neither is about the engine, and both are fixed by never touching the host dpkg
# database for arm64: the `.deb` files are downloaded, extracted with `dpkg -x` into a
# sysroot, and `CROSS_SYSROOT` points the build at it. That is the same shape
# `scripts/build-aarch64.sh --container` already uses, and the sysroot is also what
# `scripts/hardware-check.sh` expects.
#
# # Why the runtime closure and not just the four SDL2 packages
#
# GNU ld is asked to produce an executable, so it refuses to leave *any* undefined
# symbol in the shared libraries it links against. `libSDL2.so` alone needs libX11,
# libdrm, libgbm, ALSA, PulseAudio, libdecor, libxkbcommon and Wayland; the satellites
# add libpng, libjpeg, libwebp and HarfBuzz. Extracting only the eight SDL2 packages
# therefore downloads cleanly and then fails at the first real link with a wall of
# `undefined reference to png_read_image@PNG16_0`. The runtime closure is resolved with
# `apt-get install --print-uris` (a resolution with no install and no maintainer
# script) and every `_arm64.deb` it names is extracted too.
#
# The `-dev` packages cannot go through that resolution: `libglib2.0-dev:arm64`
# depends on `libglib2.0-dev-bin:arm64`, which Ubuntu publishes for the *host*
# architecture only, so the closure can never be satisfied by design:
#
#   libglib2.0-dev:arm64 : Depends: libglib2.0-dev-bin:arm64 (= 2.80.0-6ubuntu3.10)
#                          Depends: libglib2.0-dev-bin-linux:arm64 (= ...)
#   E: Unable to correct problems, you have held broken packages.
#
# Nothing here builds GLib, so the four `-dev` packages are fetched by name with
# `apt-get download`, which resolves nothing and installs nothing. They carry only the
# headers, the `.pc` files and the `libSDL2*.so` linker symlinks.
#
# Usage:
#   sudo scripts/install-arm64-deps.sh                  # sysroot at /tmp/r35s-sysroot
#   sudo scripts/install-arm64-deps.sh --sysroot DIR
#   SYSROOT=/path sudo -E scripts/install-arm64-deps.sh
#
# # Output contract
#
# stdout carries **one line: the sysroot path**, and nothing else. Every progress
# message, warning and download goes to stderr. `sysroot="$(sudo ... )"` is therefore
# correct, and a caller never has to guess which line is the answer.
#
# This is not cosmetic. The first version printed progress to stdout and told callers to
# take `tail -1`; `apt-get download` writes its own "Fetched 42.4 kB in 1s" line to
# stdout, so the release job captured that as `CROSS_SYSROOT` and the build died with
#
#   error: CROSS_SYSROOT=Fetched 42.4 kB in 1s (74.6 kB/s) does not exist
#
# before compiling anything (run 47123633213, 2026-12-03).
set -euo pipefail

sysroot="${SYSROOT:-/tmp/r35s-sysroot}"

usage() {
    sed -n '2,60p' "$0" | sed 's/^# \{0,1\}//'
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --sysroot) sysroot="${2:-}"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) echo "error: unknown option: $1 (try --help)" >&2; exit 2 ;;
    esac
done
[[ -n "$sysroot" ]] || { echo "error: --sysroot needs a directory" >&2; exit 2; }

if [[ "$(id -u)" != "0" ]]; then
    echo "error: run as root (sudo scripts/install-arm64-deps.sh)" >&2
    exit 1
fi

# The runner's own release, so both architectures come from the same index.
# shellcheck disable=SC1091 # a runtime file; shellcheck cannot follow it without -x
. /etc/os-release
codename="${VERSION_CODENAME:-}"
if [[ -z "$codename" ]]; then
    echo "error: /etc/os-release has no VERSION_CODENAME; cannot pick the ports suite" >&2
    exit 1
fi

# Diagnostics on stderr; stdout is reserved for the sysroot path (see the header).
#
# fd 3 keeps the caller's stdout (the pipe `$(...)` reads) and the real stdout is pointed
# at stderr, so *nothing* below can leak into the answer -- not apt-get's "Setting up
# gcc-13-aarch64-linux-gnu ..." during the amd64 install, not `dpkg -x`, not a future
# addition. The single `>&3` at the end is the only write to the caller.
#
# Redirecting each command instead was measured to be whack-a-mole: `apt-get download`
# was caught, and the amd64 `apt-get install` still put 488 lines on stdout (run
# 47123633213 captured "Fetched 42.4 kB in 1s (74.6 kB/s)" as the sysroot).
exec 3>&1 1>&2
log() { echo "==> $*"; }
warn() { echo "warning: $*"; }

log "release: ${PRETTY_NAME:-unknown} (codename '$codename')"
log "sysroot: $sysroot"

# The amd64 half: build tooling only, installed normally. None of these packages has an
# arm64 twin here, so they cannot conflict with the host's own state.
DEBIAN_FRONTEND=noninteractive apt-get update -qq
DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
    build-essential cmake pkg-config file curl ca-certificates \
    gcc-aarch64-linux-gnu g++-aarch64-linux-gnu

# The arm64 half: an index only, no `dpkg --add-architecture` and no install. Pin the
# existing sources to amd64 first, or apt tries to fetch arm64 from the amd64 mirror.
for file in /etc/apt/sources.list.d/ubuntu.sources /etc/apt/sources.list.d/debian.sources; do
    [[ -f "$file" ]] || continue
    if ! grep -q '^Architectures:' "$file"; then
        sed -i 's/^Types: deb$/Types: deb\nArchitectures: amd64/' "$file"
    fi
done
cat > /etc/apt/sources.list.d/arm64-ports.sources <<EOF
Types: deb
URIs: http://ports.ubuntu.com/ubuntu-ports
Suites: ${codename} ${codename}-updates ${codename}-security
Components: main universe
Architectures: arm64
EOF
apt-get update -qq

# Runtime packages whose dependency closure the linker needs. The `-dev` names are
# deliberately absent: their closure is unsatisfiable on the host architecture.
runtime=(
    libsdl2-2.0-0:arm64
    libsdl2-image-2.0-0:arm64
    libsdl2-mixer-2.0-0:arm64
    libsdl2-ttf-2.0-0:arm64
    # Only the QEMU smoke needs these: the EGL/GLES loaders and the software DRI
    # driver that `SDL_VIDEODRIVER=offscreen` goes through. They live in the same
    # sysroot so that one `QEMU_LD_PREFIX` covers the loader, SDL2 and GL.
    libegl1:arm64
    libgles2:arm64
    libegl-mesa0:arm64
    libgl1-mesa-dri:arm64
    libgbm1:arm64
)
# ... and the four that carry the headers, the `.pc` files and the `.so` symlinks.
dev=(
    libsdl2-dev:arm64
    libsdl2-image-dev:arm64
    libsdl2-mixer-dev:arm64
    libsdl2-ttf-dev:arm64
)

# Fresh sysroot, so a rerun cannot mix two package versions. `dpkg -x` writes the file
# tree and nothing else: no maintainer scripts, no registration, no binary executed.
rm -rf "$sysroot"
mkdir -p "$sysroot"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Resolve the arm64 runtime closure without installing anything. `--print-uris` runs
# the resolver and prints the `.deb` URLs; the amd64 entries in that output are the
# host's own already-installed packages, which are filtered out by filename.
log "resolving the arm64 runtime closure"
mapfile -t uris < <(
    DEBIAN_FRONTEND=noninteractive apt-get install --print-uris -y \
        --no-install-recommends "${runtime[@]}" 2>/dev/null |
        grep -oE "https?://[^']+_arm64\.deb" | sort -u
)
if ((${#uris[@]} == 0)); then
    echo "error: apt resolved no arm64 packages; is the arm64 ports index reachable?" >&2
    exit 1
fi
log "${#uris[@]} arm64 runtime package(s)"

# `apt-get download` for the `-dev` packages: exact names, no resolution. A missing
# entry fails loudly here rather than as "SDL2_image not found" from pkg-config later.
log "downloading ${#dev[@]} arm64 -dev package(s)"
for package in "${dev[@]}"; do
    (cd "$work" && DEBIAN_FRONTEND=noninteractive apt-get download "$package")
done

# The URLs print as `'URL' filename size hash`; take the URL only. Sequential curl with
# `-f` so a 404 is an error rather than an HTML page extracted as a `.deb`.
index=0
for url in "${uris[@]}"; do
    index=$((index + 1))
    curl -fsSL --retry 3 -o "$work/runtime-$index.deb" "$url"
done

for deb in "$work"/*.deb; do
    dpkg -x "$deb" "$sysroot"
done
log "extracted $((index + ${#dev[@]})) package(s)"

# Ubuntu 24.04 is merged-/usr: `/lib`, `/bin` and `/sbin` are symlinks created by the
# base system's maintainer scripts, not files shipped inside any `.deb`. `dpkg -x`
# therefore produces a root where `/lib` does not exist, and anything that resolves the
# ELF interpreter through the root — QEMU's `-L`, which sees the binary's
# `/lib/ld-linux-aarch64.so.1` — fails with `Could not open
# '/lib/ld-linux-aarch64.so.1': No such file or directory`. The loader is in the
# sysroot, at `usr/lib`; it is only the merged-/usr symlink that is missing.
for dir in lib bin sbin; do
    [[ -e "$sysroot/$dir" || -L "$sysroot/$dir" ]] && continue
    [[ -d "$sysroot/usr/$dir" ]] || continue
    ln -s "usr/$dir" "$sysroot/$dir"
done

# The three satellites are what the build actually links; a silent partial extraction
# would surface much later as an "undefined reference to IMG_Load".
lib_dir=""
for candidate in \
    "$sysroot/usr/lib/aarch64-linux-gnu" \
    "$sysroot/usr/lib"; do
    if [[ -e "$candidate/libSDL2_image.so" ]]; then
        lib_dir="$candidate"
        break
    fi
done

if [[ -z "$lib_dir" ]]; then
    echo "error: the arm64 SDL2 satellites were not extracted into $sysroot" >&2
    find "$sysroot" -maxdepth 5 -name 'libSDL2*' 2>/dev/null | head >&2
    exit 1
fi

# The closure is the part that used to fail at link time, so prove a few of its members
# are present before handing the sysroot to a twenty-minute build.
for soname in libpng16.so.16 libX11.so.6 libasound.so.2 libdrm.so.2; do
    [[ -e "$lib_dir/$soname" ]] ||
        warn "$soname missing from $lib_dir; the link may fail"
done

log "arm64 SDL2 satellites in $lib_dir:"
find "$lib_dir" -maxdepth 1 -name "libSDL2_*" -print 2>/dev/null | sort | head -12
echo
log "CROSS_SYSROOT=$sysroot"
echo "    CROSS_SYSROOT=$sysroot scripts/build-aarch64.sh --release"

# The one and only line on the caller's stdout.
printf '%s\n' "$sysroot" >&3
