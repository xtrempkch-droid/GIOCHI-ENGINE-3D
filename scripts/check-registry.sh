#!/usr/bin/env bash
# Is this workspace on crates.io — and is the check itself telling the truth?
#
# ## Why this exists: a 403 was read as "not published"
#
# Issue #23 carried this as evidence:
#
#   $ curl -s -o /dev/null -w "%{http_code}" https://crates.io/api/v1/crates/giochi-engine-3d
#   403
#
# The conclusion drawn ("not published") happened to be right, but the evidence proved
# nothing. crates.io answers **403** to any request whose User-Agent is missing, for
# *every* crate. Measured 2026-12-13:
#
#   giochi-engine-3d 403   giochi-engine 403   serde 403     <- no User-Agent
#   giochi-engine-3d 404   giochi-engine 404   serde 200     <- with one
#
# So the honest reading is: 403 = the request was refused (a proxy, a robots rule, a
# firewall), 404 = the crate name does not exist, 200 = it does. `serde` is queried
# first as a **control**: if it does not answer 200, this script refuses to say
# anything about our crates, because the endpoint is blocked rather than answering.
#
# Usage:
#   scripts/check-registry.sh                 # the five publishable crates
#   scripts/check-registry.sh giochi-engine   # just one
#   scripts/check-registry.sh --require       # exit 1 unless every crate is published
#                                             # at the workspace version
#
# Exit status is 0 when the *check* worked, whatever the answer is, unless `--require`
# is given: a crate that is not published is a fact to report, not an error.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

# crates.io asks for a descriptive User-Agent with contact information and rejects
# requests without one; see the header.
ua="giochi-engine-3d-registry-check/1.0 (https://github.com/xtrempkch-droid/GIOCHI-ENGINE-3D)"
api="https://crates.io/api/v1/crates"

require=0
crates=()
for arg in "$@"; do
    case "$arg" in
        --require) require=1 ;;
        -h|--help) sed -n '2,40p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        -*) echo "error: unknown option: $arg" >&2; exit 2 ;;
        *) crates+=("$arg") ;;
    esac
done
if ((${#crates[@]} == 0)); then
    crates=(giochi-engine giochi-engine-3d giochi-net giochi-engine-capi giochi-engine-lua)
fi

version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
[[ -n "$version" ]] || { echo "error: could not read the workspace version" >&2; exit 1; }

command -v curl >/dev/null 2>&1 || { echo "error: curl is required" >&2; exit 1; }

http() { curl -sS -o /dev/null -w '%{http_code}' -H "User-Agent: $ua" "$1" 2>/dev/null || echo "000"; }

# The control. A blocked endpoint must not be reported as "not published" — that is
# exactly the mistake this script exists to prevent.
echo "==> control: crates.io answers for a crate that certainly exists"
control="$(http "$api/serde")"
if [[ "$control" != "200" ]]; then
    cat >&2 <<EOF
error: the control request for 'serde' answered $control, not 200.

  The endpoint is reachable but refusing this client, so a 404 below would mean
  nothing. Common causes: no network, a proxy, a firewall, or a crates.io outage.
  Do not read a failure here as "the crate is not published".

  Try: curl -sS -o /dev/null -w '%{http_code}' -H 'User-Agent: test' $api/serde
EOF
    exit 1
fi
echo "    serde: 200"

echo
echo "==> workspace version: $version"
echo

status=0
published=0
not_published=0
drift=0
printf '%-22s %-6s %s\n' "crate" "HTTP" "result"
for crate in "${crates[@]}"; do
    code="$(http "$api/$crate")"
    case "$code" in
        200)
            # The crate name is taken. Whose is it? crates.io does not expose the owner
            # in this payload, so the version is the check that matters here: the
            # registry's newest version is compared with the workspace's.
            body="$(curl -sS -H "User-Agent: $ua" "$api/$crate" 2>/dev/null || true)"
            newest="$(grep -oE '"max_stable_version":"[^"]*"' <<<"$body" | head -1 | cut -d'"' -f4)"
            [[ -n "$newest" ]] || newest="(unknown)"
            if [[ "$newest" == "$version" ]]; then
                printf '%-22s %-6s %s\n' "$crate" "$code" "published at $newest"
            else
                printf '%-22s %-6s %s\n' "$crate" "$code" "published, newest is $newest (workspace has $version)"
                drift=$((drift + 1))
            fi
            published=$((published + 1))
            ;;
        404)
            printf '%-22s %-6s %s\n' "$crate" "$code" "not published"
            not_published=$((not_published + 1))
            ((require)) && status=1
            ;;
        403)
            printf '%-22s %-6s %s\n' "$crate" "$code" "REFUSED (403) — this proves nothing; is the User-Agent sent?"
            status=1
            ;;
        000)
            printf '%-22s %-6s %s\n' "$crate" "$code" "no answer — network blocked?"
            status=1
            ;;
        *)
            printf '%-22s %-6s %s\n' "$crate" "$code" "unexpected"
            status=1
            ;;
    esac
done

echo
if ((published == 0)); then
    echo "$not_published of ${#crates[@]} crate(s) are not on crates.io."
    echo "This repository does not publish to a registry: releases carry the source"
    echo "tarball and SHA256SUMS instead (docs/CONSUMING.md, option B)."
    echo "Nothing is broken — a registry is a distribution choice, not a requirement."
fi
if ((drift)); then
    echo
    echo "$drift crate(s) exist on crates.io at a version other than $version."
    echo "If those are ours, the workspace and the registry have diverged."
fi
if ((status)) && ((require)); then
    echo
    echo "error: --require was given and not every crate is published at $version" >&2
fi
exit "$status"
