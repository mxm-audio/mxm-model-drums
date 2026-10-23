"""A kit's drums built and gated, one at a time at low priority: each drum built from its takes
(`build --metal yes`), its levels solved on its parts against its takes (`--solve yes`, the build's
last step: `twf_build/solve.rs`; the drum as read is kept in its `built/`), judged by
`drum_gate.py`, and put on the review page when it passes. A drum that fails stays off, with what
fails and the part of it that makes the fault.

    python drum_kit.py <manifest.tsv> <kit.tsv> --out <builds dir> --site <site dir>
        [--kit "Big Rusty"] [--fit EXE] [--listen EXE] [--page-tools DIR] [--lines PATH] [--only a,b]
        [--solve no]

<kit.tsv>, local like the manifest: one drum a line, tab-separated: its name in the manifest, its
label on the page, its three rows on the page (a,b,c; the owner's notes and approvals are kept by
row), and optionally why it goes up although it fails (the owner's approval, say), which the page
shows. `--lines PATH` reuses the lines an earlier build read, `{drum}` in the path standing for
each drum. Each drum's build goes to `<builds dir>/<drum>`, its log beside it; its gate's work to
`<site>/gate/<drum>`.

What waits, with what each waiting drum still fails, is kept in `<site>/waiting.json` across runs;
the page itself shows only the drums (the owner, 2026-10-16: "I dont need all the text in the start")

The build reads the takes and the twf-resolver sets every level against them on the parts
(`twf_build::solve`); with `--solve no` the build meets each layer against its take in its own
renders instead (`twf_build::metal`). What the gate still fails is either a check neither meets, or
what the voice cannot play: read the part the gate names before changing anything.
"""

import argparse
import json
import subprocess
import sys
from pathlib import Path

import drum_gate as gate


def build(fit, manifest, drum, out, lines, solve=True):
    """The drum built as read into `out/<drum>` (its patch in `out/<drum>/<drum>`), its levels solved
    unless `solve` is off; its log beside it. True when it built."""
    out.mkdir(parents=True, exist_ok=True)
    args = [str(fit), manifest, "build", "--drum", drum, "--metal", "yes", "--passes", "0",
            "--solve", "yes" if solve else "no", "--out", str(out / drum)]
    if lines and Path(lines.format(drum=drum)).exists():
        args += ["--lines", lines.format(drum=drum)]
    log = out / f"{drum}.log"
    with open(log, "w", encoding="utf-8") as f:
        subprocess.run(args, stdout=f, stderr=subprocess.STDOUT)
    text = log.read_text(encoding="utf-8", errors="replace")
    for line in text.splitlines():
        if any(k in line for k in ("met in its render", "matched to its take", "dropped", "rest pitch", "strike table",
                                "tick:", "softened", "built:", "levers moved", "solved:")):
            print(f"  {line.strip()}")
    return "built:" in text


def say_waiting(site, page_tools, waiting):
    """`waiting` ({drum: (label, what it fails)}) kept in `<site>/waiting.json` with the earlier
    runs' (a drum on the page now leaves it), a summary in `<site>/notes.html`, and the page
    rewritten."""
    path = site / "waiting.json"
    kept = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}
    state_path = site / "gate.json"
    state = json.loads(state_path.read_text(encoding="utf-8")) if state_path.exists() else {}
    kept.update({d: list(v) for d, v in waiting.items()})
    for drum in state:
        if drum not in waiting:
            kept.pop(drum, None)
    path.write_text(json.dumps(kept, indent=1), encoding="utf-8")
    # The page's own record of the owner's verdicts, by row.
    review_path = site / "review.json"
    review = json.loads(review_path.read_text(encoding="utf-8")) if review_path.exists() else {}
    approved = [d["label"] for d in state.values()
                if all(review.get(str(h["id"]), {}).get("status") == "approved" for h in d["hits"])]
    new = [d["label"] for d in state.values() if d["label"] not in approved]
    line = (f"<b>To review: {gate.esc('; '.join(new))}.</b> " if new
            else "<b>Nothing new to review.</b> ")
    if approved:
        line += f"Approved already: {gate.esc('; '.join(approved))}. "
    if kept:
        line += ("Not here yet, still failing the checks every drum passes before it reaches you: "
                 + "; ".join(f"<b>{gate.esc(label)}</b> ({gate.esc(why)})" for label, why in kept.values())
                 + ". Each comes here once it passes.")
    (site / "notes.html").write_text(line + "<br><br>\n", encoding="utf-8")
    if state:
        gate.write_page(site, page_tools, state)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("manifest")
    ap.add_argument("kit_list", type=Path)
    ap.add_argument("--out", required=True, type=Path)
    ap.add_argument("--site", required=True, type=Path)
    ap.add_argument("--kit", default="", help="the kit's name on the page")
    ap.add_argument("--fit", type=Path, default=gate.FIT)
    ap.add_argument("--listen", type=Path, default=gate.LISTEN)
    ap.add_argument("--page-tools", type=Path, default=gate.PAGE_TOOLS)
    ap.add_argument("--lines", help="reuse the lines an earlier build read: a path with {drum} in it")
    ap.add_argument("--only", help="these drums of the list, a,b")
    ap.add_argument("--solve", default="yes", choices=("yes", "no"),
                    help="solve each build's levels on its parts (the default)")
    args = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    gate.lower_priority()
    fit, listen, site = args.fit.resolve(), args.listen.resolve(), args.site.resolve()
    drums = [r.split("\t") for r in args.kit_list.read_text(encoding="utf-8").splitlines()
             if r.strip() and not r.startswith("#")]
    only = set(args.only.split(",")) if args.only else None
    summary, waiting = [], {}
    for row in drums:
        drum, label, ids = row[0], row[1], row[2]
        why = row[3] if len(row) > 3 and row[3].strip() else None
        if only and drum not in only:
            continue
        print(f"\n=== {label} ({drum}): building")
        if not build(fit, args.manifest, drum, args.out.resolve(), args.lines, args.solve == "yes"):
            summary.append(f"{label}: did not build, see {args.out / (drum + '.log')}")
            waiting[drum] = (label, "it did not build")
            continue
        hits, body_hz = gate.judge(fit, listen, args.manifest, args.out.resolve() / drum, drum, site / "gate" / drum,
                                   label)
        failing = [h for h in hits if h["fails"]]
        if failing and not why:
            fails = "; ".join(f"{h['label'].split(', ')[-1]}: {', '.join(h['fails'])}" for h in failing)
            summary.append(f"{label}: stays off the page, {fails}")
            waiting[drum] = (label, fails)
            continue
        gate.publish(site, args.page_tools, drum, label, args.kit, body_hz, hits,
                     gate.page_ids(site, drum, ids), why if failing else None)
        summary.append(f"{label}: on the page" + (f", although it fails ({why})" if failing else ""))
    say_waiting(site, args.page_tools, waiting)
    print("\n=== The kit")
    for s in summary:
        print(f"  {s}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
