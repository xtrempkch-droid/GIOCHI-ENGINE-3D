#!/usr/bin/env bash
# Builds the consumable source artifact for the engine (issue #23, option B).
#
# The launcher (GIOCHI-APP) cannot depend on a `path = "../../GIOCHI-ENGINE-3D/..."`
# crate: that builds on a developer's machine and fails on a CI runner with
# `no such file or directory`. This script produces the tarball that a consumer
# downloads and pins by hash instead:
#
#   giochi-engine-0.5.1-source.tar.gz
#   SHA256SUMS
#
# The archive contains a **standalone workspace** with only `giochi-engine` and
# `giochi-engine-3d`, so `cargo add --path` (or a `[patch]`) works outside this
# repository and nothing refers to the editor, the racer or the Lua binding.
#
# Verification is part of the script, not a later step: both crates are compiled from
# the extracted archive, once with the default (bundled) SDL2 and once with
# `--no-default-features --features sdl2-system`, which is the combination the console
# image needs. An archive that does not build is not an artifact.
#
# Usage:
#   scripts/package-engine-source.sh                  # build + verify
#   scripts/package-engine-source.sh --out dist       # choose the output directory
#   scripts/package-engine-source.sh --no-verify      # package only (CI uploads first)
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

die() {
    echo "error: $*" >&2
    exit 1
}

out_dir="$repo_root/dist"
verify=1
while [[ $# -gt 0 ]]; do
    case "$1" in
        --out) out_dir="${2:-}"; shift 2 ;;
        --no-verify) verify=0; shift ;;
        -h|--help)
            sed -n '2,28p' "$0" | sed 's/^# \{0,1\}//'
            exit 0 ;;
        *) die "unknown option: $1 (try --help)" ;;
    esac
done
[[ -n "$out_dir" ]] || die "--out needs a directory"
mkdir -p "$out_dir"

version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
[[ -n "$version" ]] || die "could not read the workspace version from Cargo.toml"

package="giochi-engine-$version-source"
archive="$out_dir/$package.tar.gz"
staging="$(mktemp -d)"
trap 'rm -rf "$staging"' EXIT

root="$staging/$package"
mkdir -p "$root"

echo "==> staging $package ($version)"

# The two crates the launcher needs. Everything else in the workspace is a consumer.
for crate in giochi-engine giochi-engine-3d; do
    mkdir -p "$root/$crate"
    # `src`, `shaders`, `examples` and `tests`: a consumer may not need the tests, but a
    # vendor who wants to run them before trusting the archive must be able to.
    for part in src shaders examples tests benches; do
        [[ -e "$crate/$part" ]] && cp -a "$crate/$part" "$root/$crate/$part"
    done
    cp -a "$crate/Cargo.toml" "$root/$crate/Cargo.toml"
done

# The engine's own tests read these (asset formats, PNG/BMP twins).
mkdir -p "$root/assets"
cp -a assets/player.png assets/player.bmp assets/checker.png assets/checker.bmp \
    "$root/assets/" 2>/dev/null || true

cp -a LICENSE "$root/LICENSE"
cp -a README.md CHANGELOG.md "$root/" 2>/dev/null || true
mkdir -p "$root/docs"
cp -a docs/3D.md docs/PERF_LOG.md docs/DECISIONS.md docs/regras.md "$root/docs/" 2>/dev/null || true

# The workspace manifest, cut to what is in the archive: the member list and the
# `[workspace.dependencies]` table. A dependency no member uses is a warning in every
# consumer build, and a warning in a vendored dependency is a support ticket. The
# archive ships **no** `Cargo.lock`: a library consumer resolves against its own
# workspace, and the engine's lock names members (the editor, the racer, Lua) that are
# not in the archive.
python3 - "$root" <<'PY'
import re
import sys
from pathlib import Path

root = Path(sys.argv[1])
source = Path("Cargo.toml").read_text()

used = set()
for crate in ("giochi-engine", "giochi-engine-3d"):
    text = (root / crate / "Cargo.toml").read_text()
    used.update(re.findall(r"^([A-Za-z0-9_-]+) = \{ workspace = true", text, re.M))

members = 'members = [\n    "giochi-engine",\n    "giochi-engine-3d",\n]'
source, count = re.subn(r"members = \[[^\]]*\]", members, source, count=1)
if count != 1:
    raise SystemExit("error: could not find the members list in Cargo.toml")

lines = source.splitlines(keepends=True)
out = []
section = None
for line in lines:
    stripped = line.strip()
    if stripped.startswith("[") and stripped.endswith("]"):
        section = stripped
    if section == "[workspace.dependencies]":
        match = re.match(r"^([A-Za-z0-9_-]+) = ", line)
        if match and match.group(1) not in used:
            continue
    # The two members state their own `rust-version`; the inherited value would be
    # unused here, and cargo warns about it in every build.
    if section == "[workspace.package]" and re.match(r"^rust-version = ", line):
        continue
    out.append(line)

(root / "Cargo.toml").write_text("".join(out))
PY

tar -C "$staging" -czf "$archive" "$package"
(
    cd "$out_dir"
    sha256sum "$(basename "$archive")" > SHA256SUMS
)

echo "==> wrote $archive"
echo "==> wrote $out_dir/SHA256SUMS"
sed 's/^/    /' "$out_dir/SHA256SUMS"

if [[ "$verify" == "0" ]]; then
    echo "==> verification skipped (--no-verify)"
    exit 0
fi

# ---- verification: the archive must build outside this repository ----
work="$(mktemp -d)"
trap 'rm -rf "$staging" "$work"' EXIT
tar -C "$work" -xzf "$archive"
consumer="$work/$package"

echo
# Bundled SDL2 still declares `cmake_minimum_required(VERSION 3.0.x)`, which CMake 4
# refuses. A `.cargo/config.toml` inside a vendored path dependency is not read by the
# consumer's cargo, so the archive documents the variable and the verification sets it
# here — exactly what a desktop consumer has to do (docs/CONSUMING.md).
export CMAKE_POLICY_VERSION_MINIMUM="${CMAKE_POLICY_VERSION_MINIMUM:-3.5}"
echo "==> verifying: cargo check -p giochi-engine-3d (bundled SDL2)"
(
    cd "$consumer"
    cargo check -p giochi-engine-3d
)

echo
echo "==> verifying: cargo check -p giochi-engine-3d --no-default-features --features sdl2-system"
(
    cd "$consumer"
    cargo check -p giochi-engine-3d \
        --no-default-features --features sdl2-system
)

echo
echo "source archive OK: $archive"
