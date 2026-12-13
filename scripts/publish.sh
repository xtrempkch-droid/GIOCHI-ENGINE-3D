#!/usr/bin/env bash
# Publish the workspace to crates.io, in the only order that can work.
#
# ## Why an order, and why it is checked rather than assumed
#
# `cargo publish` resolves a crate's dependencies **from the registry**, never from the
# workspace. A crate whose path dependency is not on crates.io yet cannot be published,
# and `cargo publish --dry-run` says so plainly. Measured on 2026-12-13, before anything
# was published:
#
#   giochi-engine        dry-run OK      (no path dependencies)
#   giochi-net           dry-run OK      (no path dependencies)
#   giochi-engine-3d     dry-run FAILED  no matching package named `giochi-engine` found
#   giochi-engine-capi   dry-run FAILED  no matching package named `giochi-engine` found
#   giochi-engine-lua    dry-run FAILED  no matching package named `giochi-engine` found
#
# So the layers are: `giochi-engine` and `giochi-net` first, then `giochi-engine-3d`,
# then `giochi-engine-capi` and `giochi-engine-lua` (both depend on the 3D crate or on
# the C ABI's own dependency set).
#
# ## What this script cannot do
#
# It cannot create a crates.io account or a token. `cargo login` stores the token in
# `$CARGO_HOME/credentials.toml`, and until that file exists every command here stops
# with an explanation instead of a 401 from the registry.
#
# Publishing is also **irreversible**: a version can be yanked, never deleted, and the
# number can never be reused — not even after a yank. That is why this script refuses to
# publish from a dirty tree and refuses to publish a version that is already on the
# registry.
#
# ## Scope
#
# `--minimal` publishes only `giochi-engine` and `giochi-engine-3d`, which is everything a
# 3D consumer needs: `giochi-engine-3d` is the crate the launcher depends on, and it is the
# only path dependency of it. `giochi-net`, `giochi-engine-capi` and `giochi-engine-lua`
# are independent additions and can be published later at the same version.
#
# Usage:
#   scripts/publish.sh --check                # no token needed: what would be published,
#                                             # and what is blocked behind what
#   scripts/publish.sh --check --minimal      # only the two crates a 3D consumer needs
#   scripts/publish.sh --publish              # the real thing, after `cargo login`
#   scripts/publish.sh --publish --minimal
#
# Exit status: 0 when the requested mode finished without an unexpected failure.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

die() { echo "error: $*" >&2; exit 1; }
log() { echo "==> $*"; }

mode=""
scope=all
for arg in "$@"; do
    case "$arg" in
        --check|--dry-run) mode=check ;;
        --publish) mode=publish ;;
        --minimal) scope=minimal ;;
        --all) scope=all ;;
        -h|--help) sed -n '2,50p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) die "unknown option: $arg (try --help)" ;;
    esac
done
[[ -n "$mode" ]] || die "choose --check or --publish (try --help)"

version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
[[ -n "$version" ]] || die "could not read the workspace version from Cargo.toml"

# Dependency layers. A crate only appears once every crate it depends on appears above.
layers_all=(
    "giochi-engine giochi-net"
    "giochi-engine-3d"
    "giochi-engine-capi giochi-engine-lua"
)
# The two crates a 3D consumer actually links. `giochi-engine-3d` has exactly one path
# dependency, `giochi-engine`, so this set is closed.
layers_minimal=(
    "giochi-engine"
    "giochi-engine-3d"
)
if [[ "$scope" == "minimal" ]]; then
    layers=("${layers_minimal[@]}")
else
    layers=("${layers_all[@]}")
fi

log "workspace version: $version"
log "mode: $mode"
log "scope: $scope ($(printf '%s' "${layers[*]}"))"

# ---------------------------------------------------------------------------
# Preconditions for publishing. `--check` reports them; `--publish` enforces them.
# ---------------------------------------------------------------------------
preconditions_failed=0
check() {
    local label="$1"; shift
    if "$@"; then
        echo "  ok       $label"
    else
        echo "  FAIL     $label" >&2
        preconditions_failed=$((preconditions_failed + 1))
    fi
}

tree_clean() { [[ -z "$(git status --porcelain)" ]]; }
# The tag and HEAD must describe the same *crate contents*, which is stricter and more
# useful than "the same commit".
#
# Same commit is the normal case and passes first. But a commit after the tag that touches
# only `scripts/`, `.github/` or a document does not change what `cargo package` uploads,
# and requiring the tag to move for it produced real friction: on 2026-12-13 the tag
# `v0.5.6` was cut, a two-line fix to this very script followed, and the only way to
# publish would have been to move a published tag again — the thing this repository
# already decided is worse than publishing the next version.
#
# So the fallback is: the tag is an ancestor of HEAD, and nothing that goes into the
# published crates changed since it. The path list is the crate directory plus the files
# `cargo package` copies in from the repository root (`readme`, `license`). The workspace
# manifest is included because the packaged manifest inherits from it.
published_paths() {
    local layer crate
    for layer in "${layers[@]}"; do
        for crate in $layer; do
            [[ -d "$crate" ]] && printf '%s\n' "$crate"
        done
    done
    printf '%s\n' README.md LICENSE Cargo.toml
}

tag_matches() {
    local tag="v$version"
    git rev-parse -q --verify "refs/tags/$tag" >/dev/null 2>&1 || return 1
    if [[ "$(git rev-list -n1 "$tag")" == "$(git rev-parse HEAD)" ]]; then
        return 0
    fi
    git merge-base --is-ancestor "$tag" HEAD 2>/dev/null || return 1
    local paths=()
    mapfile -t paths < <(published_paths)
    ((${#paths[@]})) || return 1
    git diff --quiet "$tag" HEAD -- "${paths[@]}"
}
# A token has to be *usable*, which is not the same as the file existing. Cargo parses
# `credentials.toml` as TOML; a file holding the bare token (what pasting it into a file by
# hand produces) parses as nothing and cargo fails later with a message about the
# registry rather than about the file. Measured 2026-12-13: `credentials.toml` with a
# single bare-token line and no `=`.
token_file() {
    local home="${CARGO_HOME:-$HOME/.cargo}"
    for candidate in "$home/credentials.toml" "$home/credentials"; do
        [[ -f "$candidate" ]] && { printf '%s' "$candidate"; return 0; }
    done
    return 1
}

has_token() {
    local file
    file="$(token_file)" || return 1
    # `token = "..."`, either under `[registry]` or a named `[registries.<name>]`.
    grep -qE '^[[:space:]]*token[[:space:]]*=' "$file"
}
version_not_published() {
    local code
    code="$(curl -sS -o /dev/null -w '%{http_code}' \
        -H 'User-Agent: giochi-publish-check (https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D)' \
        "https://crates.io/api/v1/crates/giochi-engine/$version" 2>/dev/null || echo 000)"
    # 200 means this exact version exists and can never be uploaded again.
    [[ "$code" == "404" ]]
}

if [[ "$mode" == "publish" ]]; then
    log "preconditions"
    if ! has_token; then
        # Two different problems, two different messages: a missing file, and a file that
        # exists but is not TOML (the common way to get this wrong).
        if file="$(token_file)"; then
            cat >&2 <<EOF
error: $file exists but carries no \`token = "..."\` assignment. Nothing was published.

  Cargo parses that file as TOML, so a bare token pasted into it is not read at all.
  Fix it by running \`cargo login\` and pasting the token when prompted — it writes the
  correct structure. Do not paste the token into an editor and save it as
  \`credentials.toml\`: that is how the file ends up unreadable and the failure looks
  like a registry problem instead of a file problem.
EOF
            exit 1
        fi
        cat >&2 <<'EOF'
error: no crates.io token. Nothing was published.

  `cargo publish` needs a token, and only the owner of the names can create one:

    1. sign in at https://crates.io with the GitHub account that owns this project
    2. create a token at https://crates.io/settings/tokens
       (scopes: publish-new, publish-update)
    3. cargo login            # paste it; it is stored in ~/.cargo/credentials.toml

  Do not put the token in a workflow file or in a chat: it is a credential, and a
  token in version control is a token that can be exfiltrated by a pull request.
EOF
        exit 1
    fi
    check "the working tree is clean" tree_clean
    check "the tag v$version publishes these crate contents" tag_matches
    check "giochi-engine $version is not already published" version_not_published
    if ((preconditions_failed)); then
        # The likely second run: everything already published. Say so, because "1
        # precondition failed" reads like a defect when the work is done.
        # "2 preconditions failed" is misleading here: one of them is this explanation.
        if ! version_not_published; then
            cat >&2 <<EOF

giochi-engine $version is already on crates.io: this version was published.
A version can never be replaced, so re-running this script is a no-op by design.
To publish new contents, cut the next version — \`scripts/publish.sh\` reads it from
Cargo.toml, and the release workflow tags it.
EOF
            exit 0
        fi
        die "$preconditions_failed precondition(s) failed; nothing was published"
    fi
fi

# ---------------------------------------------------------------------------
# The dry run. Always executed, in both modes: it is the cheapest way to learn that a
# manifest is not publishable, and it runs `cargo package` + a build from the archive.
# ---------------------------------------------------------------------------
blocked=0
failed=0
for layer in "${layers[@]}"; do
    for crate in $layer; do
        log "$crate"
        if output="$(cargo publish --dry-run -p "$crate" --allow-dirty 2>&1)"; then
            echo "  ok       dry run passed"
        else
            # A dependency that is not on the registry yet is expected, not broken: the
            # same crate passes once its layer is published. Anything else is a defect.
            # Two shapes, one meaning: the dependency is not on the registry yet.
            #   first publish:  "no matching package named `x` found"
            #   later version:  "failed to select a version for the requirement `x = "^0.5.7"`"
            # A new version of an already-published crate hits the second, which was
            # measured on 2026-12-13 publishing 0.5.7 straight after 0.5.6.
            if grep -qE 'no matching package named|failed to select a version for the requirement' <<<"$output"; then
                missing="$(grep -oE 'no matching package named .*|failed to select a version for the requirement .*' <<<"$output" | head -1)"
                echo "  blocked  $missing is not on crates.io yet (publish the earlier layer first)"
                blocked=$((blocked + 1))
            else
                echo "$output" | tail -15 >&2
                echo "  FAIL     dry run" >&2
                failed=$((failed + 1))
            fi
        fi
    done
done

echo
if ((failed)); then
    die "$failed crate(s) failed the dry run for a reason other than an unpublished dependency"
fi
if ((blocked)) && [[ "$mode" == "check" ]]; then
    echo "$blocked crate(s) are blocked behind an unpublished dependency."
    echo "That is the expected state before the first publish; it clears layer by layer."
fi

if [[ "$mode" == "check" ]]; then
    echo
    echo "Checked without publishing anything. To publish:"
    echo
    echo "  1. sign in at https://crates.io with the GitHub account that owns this project"
    echo "  2. create a token at https://crates.io/settings/tokens"
    echo "     (scopes: publish-new, publish-update)"
    echo "  3. cargo login            # paste the token; it is written to ~/.cargo/credentials.toml"
    echo "  4. scripts/publish.sh --publish"
    echo
    echo "Nothing here can do steps 1-3: the account and the token are the owner's."
    exit 0
fi

# ---------------------------------------------------------------------------
# The real publish, one crate at a time, waiting for the index between layers so the
# next layer can actually resolve its dependency.
# ---------------------------------------------------------------------------
index_has() {
    local crate="$1" want="$2" code
    code="$(curl -sS -o /dev/null -w '%{http_code}' \
        -H 'User-Agent: giochi-publish-check (https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D)' \
        "https://crates.io/api/v1/crates/$crate/$want" 2>/dev/null || echo 000)"
    [[ "$code" == "200" ]]
}

for layer in "${layers[@]}"; do
    for crate in $layer; do
        log "publishing $crate $version"
        cargo publish -p "$crate"
    done
    # The crate has to be resolvable before the next layer compiles against it.
    for crate in $layer; do
        for attempt in $(seq 1 30); do
            if index_has "$crate" "$version"; then
                echo "  $crate $version is on the registry"
                break
            fi
            if ((attempt == 30)); then
                die "$crate $version is not on crates.io after 5 minutes; stop and check the registry"
            fi
            sleep 10
        done
    done
done

echo
log "all crates published at $version"
echo "Check the docs.rs build for giochi-engine before announcing it: it compiles SDL2"
echo "from source there (see the docs.rs metadata in its manifest)."
