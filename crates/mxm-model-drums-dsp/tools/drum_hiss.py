"""A build's ring cut where its take is down to its noise floor, as the gate reads the hiss
(`drum_gate.hiss`): for each layer and each hiss band (2-4, 4-8, 8-16 kHz) where the model stands
over the take's floor less than `drum_gate.FLOOR_UNDER_DB` under, the metal bands under it lose the
excess and a margin at every curve point from the moment the take sits at its floor; judged again, up
to three rounds. It never cuts before the take is at its floor, so a ring the take holds stays.

    python drum_hiss.py <manifest> <drum> <from> <to> [--fit EXE] [--keep 0,2]

`--keep` names readings left as they are (0 the softest, 2 the hardest): the strengths the owner
approved, which must stay exactly as heard.

Each round renders the build through the fit's `page` (about 20 s a layer, at low priority). Local
only: the renders hold the recordings, third-party and research-only.
"""

import argparse
import shutil
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import drum_gate as g  # noqa: E402
import drum_hand as h  # noqa: E402

MARGIN_DB = 6.0
# A metal band is under a hiss band where a tenth of its width or more, in octaves, falls in it.
UNDER_SHARE = 0.1


def under(metal):
    """The metal's bands under each hiss band, from the build's own edges (fourteen geometric bands
    from `lo_hz` to `hi_hz`): a build whose bands start at 25 Hz has its 2-4 kHz in bands 9 and 10,
    where one from 50 Hz has it in 8 to 10."""
    lo = float(next(r for r in metal if r[0] == "lo_hz")[1])
    hi = float(next(r for r in metal if r[0] == "hi_hz")[1])
    edges = lo * (hi / lo) ** (np.arange(15) / 14)
    out = {}
    for a, b in g.HISS_BANDS:
        out[(a, b)] = tuple(k for k in range(14)
                            if np.log(min(b, edges[k + 1]) / max(a, edges[k])) / np.log(edges[k + 1] / edges[k])
                            >= UNDER_SHARE)
    return out


def excess(m, o, rate):
    """Each hiss band's (excess over the allowed level, dB; the time the take sits at its floor, s),
    for the bands the gate reads (`drum_gate.hiss_bands`) and the model fails."""
    return {band: (db + g.FLOOR_UNDER_DB, down) for band, (db, down) in g.hiss_bands(m, o, rate).items()
            if db > -g.FLOOR_UNDER_DB}


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("manifest")
    ap.add_argument("drum")
    ap.add_argument("src", type=Path)
    ap.add_argument("dst", type=Path)
    ap.add_argument("--fit", type=Path, default=g.FIT)
    ap.add_argument("--keep", default="", help="readings left as they are, a,b (0 the softest)")
    a = ap.parse_args()
    keep = {int(k) for k in a.keep.split(",") if k}
    sys.stdout.reconfigure(encoding="utf-8")
    g.lower_priority()
    if a.dst.exists():
        shutil.rmtree(a.dst)
    shutil.copytree(a.src, a.dst, ignore=shutil.ignore_patterns("_render"))
    bands_under = under(h.read_rows(a.dst / a.drum / "metal.tsv"))
    for round_ in range(3):
        hits, _ = g.judge(a.fit.resolve(), g.LISTEN, a.manifest, a.dst, a.drum, a.dst / "_hiss", a.dst.name,
                          say=lambda *_: None)
        edits = []
        for slot, hit in enumerate(hits):
            if slot in keep:
                continue
            for band, (db, down) in excess(hit["m"], hit["o"], hit["rate"]).items():
                cut = -(db + MARGIN_DB)
                # A take down at its floor only past the last point (the free sizzle crash's at 8.1 s):
                # the last point, which the ring falls from (2026-10-19; cutting none, it said no hiss
                # was left with its model 14 dB over the floor).
                knots = [k for k, ms in enumerate(h.KNOT_MS) if ms / 1000.0 >= down] or [len(h.KNOT_MS) - 1]
                edits += [f"band:{slot}:{b}:{k}={cut:.1f}" for b in bands_under[band] for k in knots]
                print(f"round {round_ + 1}, layer {slot}: {band[0]}-{band[1]} Hz {db:+.1f} dB over, from {down:.1f} s",
                      flush=True)
        if not edits:
            print(f"{a.dst}: no hiss left", flush=True)
            break
        named_p, metal_p = a.dst / a.drum / "fit-named.tsv", a.dst / a.drum / "metal.tsv"
        named, metal = h.read_rows(named_p), h.read_rows(metal_p)
        for e in edits:
            h.edit(named, metal, e)
        h.write_rows(metal_p, metal)
    shutil.rmtree(a.dst / "_hiss", ignore_errors=True)


if __name__ == "__main__":
    main()
