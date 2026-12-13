#!/usr/bin/env python3
"""Compares two directories of criterion estimates and fails on a regression.

Phase 18b. `cargo bench` prints a percentage, but criterion always exits 0: deciding
whether a change is a regression is left to the caller. This is that caller.

Both directories are criterion's output tree (`target/criterion` by default). Every
benchmark is identified by its path relative to the tree, so a benchmark that exists on
only one side is reported rather than silently ignored — a benchmark that disappeared is
a regression too, because it is coverage that was lost.

Usage:

    scripts/perf-compare.py --baseline /tmp/main-criterion --candidate target/criterion \\
        --threshold 10

Exit status is 1 if any benchmark's median is more than `--threshold` percent slower in
the candidate than in the baseline, or if the two trees do not have the same benchmarks.

Only the median is used: criterion's mean is dragged around by the occasional outlier
that a shared machine produces, and p99 is not what a benchmark of a fixed workload is
trying to report.

# The noise floor

A percentage threshold has no meaning below the resolution of the instrument. Measured on
2026-12-13 (run 49105996019): `engine_overhead/frame_stats/read` went from 10.1 ns to
29.5 ns, a "+191.8% regression" that failed the gate on a commit that changed only
`Cargo.toml` metadata. Reading a `CLOCK_MONOTONIC` costs tens of nanoseconds, so 10 ns and
29 ns are one clock tick and two — the benchmark measures the harness, not the engine.
`frame_stats/read` copies a handful of integers (`black_box(engine.frame_stats())`), and
criterion's own per-iteration overhead is of the same order.

Benchmarks whose **baseline** median is below `--noise-floor` (default 100 ns) are
printed with `~` and are **not** gated. They stay visible — a benchmark that silently
vanished from the report would be worse than one that is not graded — and the summary
states how many were skipped, so a growing pile of ungraded benchmarks is itself a signal
that the benchmark needs a bigger unit of work, not a smaller threshold.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

# Criterion writes `<group>/<function>/<parameter>/new/estimates.json`.
NEW = "new/estimates.json"


def load_medians(root: Path) -> dict[str, float]:
    """Maps benchmark path -> median estimate, in nanoseconds."""
    estimates: dict[str, float] = {}
    for path in sorted(root.rglob(NEW)):
        relative = path.relative_to(root).parent.parent.as_posix()
        try:
            data = json.loads(path.read_text())
        except (OSError, json.JSONDecodeError) as error:
            print(f"warning: {path}: {error}", file=sys.stderr)
            continue
        median = data.get("median", {}).get("point_estimate")
        if median is None:
            print(f"warning: {path}: no median", file=sys.stderr)
            continue
        estimates[relative] = float(median)
    return estimates


def format_duration(nanoseconds: float) -> str:
    if nanoseconds >= 1e9:
        return f"{nanoseconds / 1e9:.3f} s"
    if nanoseconds >= 1e6:
        return f"{nanoseconds / 1e6:.3f} ms"
    if nanoseconds >= 1e3:
        return f"{nanoseconds / 1e3:.3f} us"
    return f"{nanoseconds:.1f} ns"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", required=True, type=Path)
    parser.add_argument("--candidate", required=True, type=Path)
    parser.add_argument(
        "--threshold",
        type=float,
        default=10.0,
        help="percent slower than the baseline that counts as a regression (default 10)",
    )
    parser.add_argument(
        "--noise-floor",
        type=float,
        default=100.0,
        metavar="NANOSECONDS",
        help="benchmarks whose baseline median is below this are reported but not "
        "gated (default 100; see the module docstring for why)",
    )
    parser.add_argument(
        "--allow-missing",
        action="store_true",
        help="do not fail when a benchmark is present on only one side",
    )
    arguments = parser.parse_args()

    baseline = load_medians(arguments.baseline)
    candidate = load_medians(arguments.candidate)

    if not baseline:
        print(f"error: no estimates under {arguments.baseline}", file=sys.stderr)
        return 2
    if not candidate:
        print(f"error: no estimates under {arguments.candidate}", file=sys.stderr)
        return 2

    only_baseline = sorted(set(baseline) - set(candidate))
    only_candidate = sorted(set(candidate) - set(baseline))

    regressions: list[tuple[str, float, float, float]] = []
    improvements: list[tuple[str, float, float, float]] = []
    ungraded: list[tuple[str, float, float]] = []
    print(f"{'benchmark':<52} {'baseline':>10} {'candidate':>10} {'change':>9}")
    print("-" * 84)
    for name in sorted(set(baseline) & set(candidate)):
        before = baseline[name]
        after = candidate[name]
        # A baseline of zero would be a benchmark that measured nothing; report it rather
        # than dividing by it.
        if before <= 0.0:
            print(f"{name:<52} {'-':>10} {format_duration(after):>10} {'n/a':>9}")
            continue
        change = (after - before) / before * 100.0
        # Below the noise floor a percentage is measuring the clock, not the code.
        if before < arguments.noise_floor:
            ungraded.append((name, before, after))
            print(
                f"{name:<52} {format_duration(before):>10} "
                f"{format_duration(after):>10} {change:>+8.1f}%~"
            )
            continue
        flag = " "
        if change > arguments.threshold:
            flag = "!"
            regressions.append((name, before, after, change))
        elif change < -arguments.threshold:
            flag = "+"
            improvements.append((name, before, after, change))
        print(
            f"{name:<52} {format_duration(before):>10} "
            f"{format_duration(after):>10} {change:>+8.1f}%{flag}"
        )

    for name in only_baseline:
        print(f"{name:<52} missing from the candidate", file=sys.stderr)
    for name in only_candidate:
        print(f"{name:<52} new in the candidate", file=sys.stderr)

    print(
        f"\nthreshold +/-{arguments.threshold:.1f}%: "
        f"{len(regressions)} regression(s), {len(improvements)} improvement(s)"
    )
    if ungraded:
        print(
            f"{len(ungraded)} benchmark(s) below the {arguments.noise_floor:.0f} ns noise "
            f"floor, reported but not gated (~): "
            + ", ".join(name for name, _, _ in ungraded)
        )

    status = 0
    if regressions:
        print("\nregressions:", file=sys.stderr)
        for name, before, after, change in regressions:
            print(
                f"  {name}: {format_duration(before)} -> {format_duration(after)} "
                f"({change:+.1f}%)",
                file=sys.stderr,
            )
        status = 1
    if (only_baseline or only_candidate) and not arguments.allow_missing:
        print(
            "\nerror: the baseline and the candidate do not measure the same benchmarks",
            file=sys.stderr,
        )
        status = 1
    return status


if __name__ == "__main__":
    sys.exit(main())
