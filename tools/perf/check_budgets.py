#!/usr/bin/env python3
"""Compare a linux-measure.sh / windows-measure.ps1 summary with the §7 budgets.

The budgets live in tools/perf/budgets.json (source of truth: `docs/FLUTTER_MIGRATION_PLAN.md`
§7; the Linux PSS and Windows Private Bytes ceilings are checked on the owner's GPU session and
reported only in CI).

Usage:
    tools/perf/check_budgets.py --summary idle.summary
    tools/perf/check_budgets.py --platform windows --summary win-idle.summary
    tools/perf/check_budgets.py --summary idle.summary --github-summary "$GITHUB_STEP_SUMMARY"
    tools/perf/check_budgets.py --self-test

Prints a Markdown table (also appended to --github-summary when given) and exits 1 when a metric
with an enforced budget exceeds it by more than the tolerance (10 %). A metric with
`"ci_enforced": false` is still compared and reported, but does not fail the job. A metric with
`"informational": true` and `"budget": null` is displayed for context without failing or counting
as a pending owner budget.

An empty or renamed platform section fails instead of passing with no metrics checked. The
self-test covers pass, fail, missing metric, advisory (`ci_enforced: false`), informational,
empty-metrics, and Windows platform results.
"""

import argparse
import json
import sys
from pathlib import Path


def parse_summary(path):
    values = {}
    for line in Path(path).read_text(encoding="utf-8").splitlines():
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


def evaluate(values, budgets, platform="linux"):
    """Return (markdown, failures, advisory, compared) for a parsed summary and budget config."""
    tolerance = float(budgets.get("tolerance_pct", 10))
    platform_title = platform.capitalize()
    metrics = budgets.get(platform)

    if not isinstance(metrics, dict) or not metrics:
        markdown = "\n".join(
            [
                f"### {platform_title} performance",
                "",
                f"**FAILED**: no {platform_title} metrics in `tools/perf/budgets.json` (the `{platform}` key is "
                "missing or empty). A renamed metric would otherwise pass with nothing checked.",
            ]
        )
        return markdown + "\n", 1, 0, 0

    label = values.get("label", "sample")
    rows = []
    failures = 0
    pending = 0
    skipped = 0
    advisory = 0
    compared = 0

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
        informational = bool(metric.get("informational", False))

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
            if informational:
                status = "informational"
            else:
                status = "no budget (owner decision pending)"
                pending += 1
        elif measured > limit and not enforced:
            # The §7 number is a product budget measured on the owner's machine; a CI runner
            # without a real GPU is not that environment. Report the comparison, do not gate.
            status = "over §7 budget (reported only)"
            advisory += 1
            compared += 1
        elif measured > limit:
            status = "FAIL"
            failures += 1
            compared += 1
        else:
            status = "pass"
            compared += 1

        rows.append(
            (
                metric.get("label", name),
                fmt(measured, unit),
                "—" if limit is None else fmt(limit, unit),
                status,
                metric.get("note", ""),
            )
        )

    if compared == 0 and failures == 0:
        failures += 1
        rows.append(
            (
                "(all metrics)",
                "—",
                "—",
                "FAIL (no budgeted metric compared)",
                "no budgeted metric was compared; every metric is skipped, unbudgeted or missing",
            )
        )

    lines = [
        f"### {platform_title} performance: `{label}`",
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

    return "\n".join(lines) + "\n", failures, advisory, compared


def _expect(name, condition, detail, failures):
    if condition:
        print(f"  ok   {name}")
        return failures
    print(f"  FAIL {name} ({detail})")
    return failures + 1


def self_test():
    print("check_budgets --self-test")

    def metric(budget, summary_key, enforced=True, unit="ms", label="Metric"):
        return {
            "budget": budget,
            "unit": unit,
            "summary_key": summary_key,
            "label": label,
            "ci_enforced": enforced,
        }

    pass_budgets = {
        "tolerance_pct": 10,
        "linux": {"startup": metric(10, "startup")},
    }
    fail_budgets = {
        "tolerance_pct": 10,
        "linux": {"startup": metric(10, "startup")},
    }
    missing_budgets = {
        "tolerance_pct": 10,
        "linux": {"startup": metric(10, "startup"), "memory": metric(100, "memory")},
    }
    advisory_budgets = {
        "tolerance_pct": 10,
        "linux": {"startup": metric(10, "startup", enforced=False)},
    }

    failures = 0

    _, count, advisory, compared = evaluate(
        {"label": "pass", "startup": "9"}, pass_budgets
    )
    failures = _expect(
        "a metric within its budget passes",
        count == 0 and advisory == 0 and compared == 1,
        f"failures={count} advisory={advisory} compared={compared}",
        failures,
    )

    markdown, count, advisory, _ = evaluate(
        {"label": "fail", "startup": "20"}, fail_budgets
    )
    failures = _expect(
        "an enforced budget fails when exceeded",
        count == 1 and advisory == 0 and "| FAIL |" in markdown,
        f"failures={count} advisory={advisory}",
        failures,
    )

    markdown, count, _, _ = evaluate(
        {"label": "missing", "startup": "9"}, missing_budgets
    )
    failures = _expect(
        "a budgeted metric missing from the summary fails",
        count == 1 and "FAIL (missing)" in markdown,
        f"failures={count}",
        failures,
    )

    markdown, count, advisory, compared = evaluate(
        {"label": "advisory", "startup": "20"}, advisory_budgets
    )
    failures = _expect(
        "ci_enforced false reports but does not fail",
        count == 0 and advisory == 1 and compared == 1,
        f"failures={count} advisory={advisory} compared={compared}",
        failures,
    )
    failures = _expect(
        "the advisory result is visible in the table",
        "reported only" in markdown,
        markdown,
        failures,
    )

    for name, budgets in (
        ("an empty linux section fails", {"tolerance_pct": 10, "linux": {}}),
        (
            "a renamed linux section fails",
            {"tolerance_pct": 10, "linux_renamed": {"startup": metric(10, "startup")}},
        ),
        (
            "a section with only skipped metrics fails",
            {"tolerance_pct": 10, "linux": {"playing": metric(None, None)}},
        ),
    ):
        markdown, count, _, _ = evaluate({"label": "empty", "startup": "9"}, budgets)
        failures = _expect(
            name,
            count == 1 and ("no Linux metrics" in markdown or "no budgeted metric" in markdown),
            markdown,
            failures,
        )

    # Windows platform checks against the committed budgets.json (WP8.6).
    real_budgets = json.loads(
        (Path(__file__).resolve().parent / "budgets.json").read_text(encoding="utf-8")
    )
    win_pass_summary = {
        "label": "win-idle",
        "private_median_kb": str(180 * 1024),
        "working_set_median_kb": str(220 * 1024),
        "cpu_median_pct": "0.40",
        "cold_start_ms": "450",
        "cold_start_source": "app-log",
    }
    markdown, count, advisory, compared = evaluate(
        win_pass_summary, real_budgets, platform="windows"
    )
    failures = _expect(
        "windows summary within real budgets.json passes",
        count == 0
        and advisory == 0
        and compared == 3
        and "### Windows performance: `win-idle`" in markdown
        and "| informational |" in markdown,
        f"failures={count} advisory={advisory} compared={compared}",
        failures,
    )

    win_advisory_summary = dict(win_pass_summary)
    win_advisory_summary["private_median_kb"] = str(350 * 1024)
    win_advisory_summary["cold_start_ms"] = "1500"
    markdown, count, advisory, compared = evaluate(
        win_advisory_summary, real_budgets, platform="windows"
    )
    failures = _expect(
        "windows ci_enforced=false metrics report advisory without failing",
        count == 0 and advisory == 2 and compared == 3,
        f"failures={count} advisory={advisory} compared={compared}",
        failures,
    )

    win_cpu_fail_summary = dict(win_pass_summary)
    win_cpu_fail_summary["cpu_median_pct"] = "2.50"
    markdown, count, _, _ = evaluate(
        win_cpu_fail_summary, real_budgets, platform="windows"
    )
    failures = _expect(
        "windows enforced cpu_idle_pct fails when exceeded",
        count == 1 and "| FAIL |" in markdown,
        f"failures={count}",
        failures,
    )

    markdown, count, _, _ = evaluate(
        win_pass_summary, {"tolerance_pct": 10, "windows": {}}, platform="windows"
    )
    failures = _expect(
        "an empty windows section fails",
        count == 1 and "no Windows metrics" in markdown,
        markdown,
        failures,
    )

    print(
        "check_budgets: self-test OK"
        if failures == 0
        else "check_budgets: self-test FAILED"
    )
    return 0 if failures == 0 else 1


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    if hasattr(sys.stderr, "reconfigure"):
        sys.stderr.reconfigure(encoding="utf-8", errors="replace")

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--summary",
        help="linux-measure.sh --summary or windows-measure.ps1 -Summary file",
    )
    parser.add_argument(
        "--platform",
        choices=("linux", "windows"),
        default="linux",
        help="budget section to evaluate (default: linux)",
    )
    parser.add_argument(
        "--budgets",
        default=str(Path(__file__).resolve().parent / "budgets.json"),
        help="budget JSON (default: tools/perf/budgets.json)",
    )
    parser.add_argument(
        "--github-summary",
        help="append the Markdown table to this file (e.g. $GITHUB_STEP_SUMMARY)",
    )
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="run the built-in pass/fail/missing/advisory/empty-metric tests",
    )
    args = parser.parse_args()

    if args.self_test:
        return self_test()
    if not args.summary:
        parser.error("--summary is required unless --self-test is given")

    values = parse_summary(args.summary)
    budgets = json.loads(Path(args.budgets).read_text(encoding="utf-8"))
    markdown, failures, _, _ = evaluate(values, budgets, platform=args.platform)

    sys.stdout.write(markdown)
    if args.github_summary:
        with open(args.github_summary, "a", encoding="utf-8") as handle:
            handle.write(markdown)
            handle.write("\n")

    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
