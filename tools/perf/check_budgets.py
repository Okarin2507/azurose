#!/usr/bin/env python3
"""Compare a tools/perf/linux-measure.sh summary with the §7 Linux budgets.

The budgets live in tools/perf/budgets.json (source of truth: `docs/FLUTTER_MIGRATION_PLAN.md`
§7; the PSS numbers are an owner decision pending, so they are null and only reported).

Usage:
    tools/perf/check_budgets.py --summary idle.summary
    tools/perf/check_budgets.py --summary idle.summary --github-summary "$GITHUB_STEP_SUMMARY"

Prints a Markdown table (also appended to --github-summary when given) and exits 1 when a metric
with an enforced budget exceeds it by more than the tolerance (10 %). A metric with
`"ci_enforced": false` is still compared and reported, but does not fail the job: cold start uses
that for the Xvfb runner, whose software rendering is not comparable with the owner's GPU session.
"""

import argparse
import json
import sys
from pathlib import Path


def parse_summary(path):
    values = {}
    for line in Path(path).read_text().splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        key, _, value = line.partition("=")
        values[key.strip()] = value.strip()
    return values


def number(values, key):
    raw = values.get(key)
    if raw is None:
        return None
    try:
        return float(raw)
    except ValueError:
        return None


def fmt(value, unit):
    if value is None:
        return "—"
    if unit == "%":
        return f"{value:.2f} %"
    if unit == "ms":
        return f"{value:.0f} ms"
    return f"{value:.1f} {unit}"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--summary", required=True, help="linux-measure.sh --summary file")
    parser.add_argument(
        "--budgets",
        default=str(Path(__file__).resolve().parent / "budgets.json"),
        help="budget JSON (default: tools/perf/budgets.json)",
    )
    parser.add_argument(
        "--github-summary",
        help="append the Markdown table to this file (e.g. $GITHUB_STEP_SUMMARY)",
    )
    args = parser.parse_args()

    values = parse_summary(args.summary)
    budgets = json.loads(Path(args.budgets).read_text())
    tolerance = float(budgets.get("tolerance_pct", 10))
    metrics = budgets.get("linux", {})

    label = values.get("label", "sample")
    rows = []
    failures = 0
    pending = 0
    skipped = 0
    advisory = 0

    for name, metric in metrics.items():
        unit = metric.get("unit", "")
        summary_key = metric.get("summary_key")
        divisor = float(metric.get("divisor", 1))
        measured = None
        if summary_key:
            raw = number(values, summary_key)
            if raw is not None:
                measured = raw / divisor

        configured = metric.get("budget")
        limit = None if configured is None else float(configured) * (1 + tolerance / 100)
        enforced = bool(metric.get("ci_enforced", True))

        if summary_key is None:
            status = "not measured in CI"
            skipped += 1
        elif measured is None:
            if configured is None:
                status = "not measured"
            else:
                status = "FAIL (missing)"
                failures += 1
        elif configured is None:
            status = "no budget (owner decision pending)"
            pending += 1
        elif measured > limit and not enforced:
            # The §7 number is a product budget measured on the owner's machine; a CI runner
            # under Xvfb/llvmpipe is not that environment. Report the comparison, do not gate.
            status = "over §7 budget (reported only)"
            advisory += 1
        elif measured > limit:
            status = "FAIL"
            failures += 1
        else:
            status = "pass"

        rows.append(
            (
                metric.get("label", name),
                fmt(measured, unit),
                "—" if limit is None else fmt(limit, unit),
                status,
                metric.get("note", ""),
            )
        )

    lines = [
        f"### Linux performance: `{label}`",
        "",
        "Budgets: `docs/FLUTTER_MIGRATION_PLAN.md` §7.2 through `tools/perf/budgets.json` "
        f"(tolerance {tolerance:g} %).",
        "",
        "| Metric | Measured | Budget incl. tolerance | Result | Notes |",
        "|---|---|---|---|---|",
    ]
    for label_text, measured_text, limit_text, status, note in rows:
        note = note.replace("|", "\\|")
        lines.append(
            f"| {label_text} | {measured_text} | {limit_text} | {status} | {note} |"
        )
    lines.append("")
    if values.get("cold_start_source"):
        lines.append(f"Cold-start source: `{values['cold_start_source']}`.")
        lines.append("")
    lines.append(
        f"Summary: {failures} failure(s), {advisory} over budget but reported only, "
        f"{pending} metric(s) without a budget, {skipped} not measured in CI."
    )

    markdown = "\n".join(lines) + "\n"
    sys.stdout.write(markdown)
    if args.github_summary:
        with open(args.github_summary, "a", encoding="utf-8") as handle:
            handle.write(markdown)
            handle.write("\n")

    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
