#!/usr/bin/env bash
# Verify that every crate builds on the Rust version it declares.
#
# ## The hole this closes
#
# Nothing checked the MSRV before. Every CI runner runs `stable` (1.100 at the time of
# writing), which is newer than every declared floor, so a dependency that raises the
# real floor cannot fail anything — the manifests keep saying `rust-version = "1.86"`
# and the claim silently becomes false.
#
# Measured on 2026-12-13, with the `egui` bump from dependabot PR #25 applied:
#
#   $ cargo +1.86.0 check -p giochi-engine --features devtools
#   error: rustc 1.86.0 is not supported by the following packages:
#     egui@0.38.0 requires rustc 1.95
#     epaint@0.38.0 requires rustc 1.95
#     ...
#
# On `stable` the same tree builds, so every other gate in this repository would have
# gone green and the crate would have been published declaring a floor it does not meet.
#
# `cargo metadata` and `cargo tree` do **not** perform this check (both were measured
# returning 0 on the violating tree); only a build does. That is why this script compiles
# instead of inspecting the graph, and why it is its own workflow with a `paths` filter:
# it is the only gate that has to install an old toolchain.
#
# ## What is checked, and against which floor
#
# Two sets, because the manifests make two promises (ADR-046, ADR-052, ADR-061):
#
#   1. each crate at its own declared `rust-version`, with default features;
#   2. the feature sets that are documented to reach the **workspace** floor and no
#      further — `devtools` (egui) and `hud` (egui again). Turning one of those on must
#      not raise the floor beyond 1.88; that is exactly the property the `egui = "0.33.3"`
#      pin exists to keep.
#
# Usage:
#   scripts/check-msrv.sh                  # everything
#   scripts/check-msrv.sh --only giochi-engine
#   scripts/check-msrv.sh --dry-run        # print the matrix, check nothing
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

dry_run=0
only=""
while [[ $# -gt 0 ]]; do
    case "$1" in
        --dry-run) dry_run=1; shift ;;
        --only) only="${2:-}"; shift 2 ;;
        -h|--help) sed -n '2,45p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "error: unknown option: $1" >&2; exit 2 ;;
    esac
done

die() { echo "error: $*" >&2; exit 1; }

workspace_floor="$(sed -n 's/^rust-version = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
[[ -n "$workspace_floor" ]] || die "could not read the workspace rust-version"

# Derive the per-crate floor from the manifest itself, so this script cannot drift from
# what is published. `rust-version.workspace = true` means "the workspace floor".
crate_floor() {
    local manifest="$1/Cargo.toml"
    [[ -f "$manifest" ]] || return 1
    local own
    own="$(sed -n 's/^rust-version = "\(.*\)".*$/\1/p' "$manifest" | head -1)"
    if [[ -n "$own" ]]; then
        printf '%s' "$own"
    elif grep -q '^rust-version\.workspace = true' "$manifest"; then
        printf '%s' "$workspace_floor"
    else
        return 1
    fi
}

# Feature sets that are documented to reach the workspace floor rather than the crate's
# own floor. Each entry is `crate:features`.
feature_floor_sets=(
    "giochi-engine:devtools"
    "giochi-engine-3d:hud"
)

echo "==> workspace floor: $workspace_floor"

checks=()
for dir in giochi-*/; do
    crate="${dir%/}"
    [[ -f "$crate/Cargo.toml" ]] || continue
    grep -q '^\[package\]' "$crate/Cargo.toml" || continue
    floor="$(crate_floor "$crate")" || continue
    checks+=("$floor|$crate|")
done

for entry in "${feature_floor_sets[@]}"; do
    checks+=("$workspace_floor|${entry%%:*}|${entry#*:}")
done

status=0
ran=0
for check in "${checks[@]}"; do
    IFS='|' read -r floor crate features <<<"$check"
    if [[ -n "$only" && "$crate" != "$only" ]]; then
        continue
    fi
    label="$crate @ $floor${features:+ (features: $features)}"
    if ((dry_run)); then
        echo "  would check $label"
        continue
    fi
    toolchain="$floor.0"
    # 1.86 -> 1.86.0; a manifest never says "1.86.0", so normalise here.
    [[ "$floor" =~ ^[0-9]+\.[0-9]+$ ]] && toolchain="$floor.0"

    echo "==> $label"
    if ! rustup toolchain list | grep -q "^$toolchain-"; then
        echo "    installing $toolchain" >&2
        rustup toolchain install "$toolchain" --profile minimal >/dev/null 2>&1 ||
            die "could not install toolchain $toolchain"
    fi
    args=(check -p "$crate" --target x86_64-unknown-linux-gnu)
    [[ -n "$features" ]] && args+=(--features "$features")
    ran=$((ran + 1))
    if output="$(cargo "+$toolchain" "${args[@]}" 2>&1)"; then
        echo "    ok"
    else
        # Distinguish "the dependency graph needs a newer rustc" — the case this gate
        # exists for — from a genuine compile error, which other gates would catch.
        if grep -q 'is not supported by the following packages' <<<"$output"; then
            echo "$output" | grep -E 'requires rustc|is not supported' | sed 's/^/    /' >&2
            echo "    FAIL: the tree needs a newer rustc than $floor" >&2
        else
            echo "$output" | tail -20 | sed 's/^/    /' >&2
            echo "    FAIL: does not compile on $floor" >&2
        fi
        status=1
    fi
done

if ((dry_run)); then
    echo
    echo "$((${#checks[@]})) check(s) would run."
    exit 0
fi
((ran > 0)) || die "no crate matched${only:+ --only $only}"

echo
if ((status)); then
    echo "MSRV check FAILED: a declared floor is not met." >&2
    echo "Either pin the dependency back or raise the declared rust-version in the" >&2
    echo "manifest — the second is a promise to consumers, so it is a decision (ADR-046)." >&2
    exit 1
fi
echo "MSRV OK: every crate builds on the version it declares ($ran check(s))."
