"""The screen for models obviously unlike their takes, before the owner hears them (the owner,
2026-10-22: "Some of the sounds you make me evaluate/compare are very obviously different from the
originals ... Some simple way to catch obvious bad ones?"), run over a site's hits.

The method is the listener's, `listen screen` (mxm-tools' `mxm-listening`, `src/screen.rs`; the owner,
2026-10-23: "Should this method not be part of the listener?"): model and take, each from its onset
and matched in body loudness, read every 5 ms in third octaves from 20 Hz to 16 kHz, judged against
two takes of the same strength; and the tail, the share of the energy over 250 Hz from 150 ms on,
the gate's sustain. Each take's noise is taken out of it: read from its end, and for Big Rusty
(`r…`) also where a band first holds still after the strike under `NOISE_CEILING_DB` (the solve's
`recording_noise`; its takes fade out, and their ends hold only the export's dither, the noise
faded under it). A gate file is rescaled: its gain back to the recording is read from its end,
where the dither's 8-16 kHz stands at `DITHER_DB` in every Big Rusty take. A hit is **obviously off** where over 15 % of it is 10 dB off and well over the
takes' own, one patch carries over 15 % of its loudness, or its tail is 8 dB short past the takes'
own. The original is the standard, never a model approved before (the owner, 2026-10-23).

    python drum_screen.py <site or gate dir> [--only drum,drum] [--ids 154,155] [--json OUT] [--map DIR]

A site is read through its `gate/<drum>/NNN-{model,take}-{cand,ref}.wav` (NNN the drum's hit, soft,
middle, hard): the model against the first take, the second take against it the yardstick. `--ids`
keeps the page rows asked for. `--map DIR` writes each hit's map, `<drum>-NNN.tsv`: per third octave
and 50 ms, the share of the loudness off there, signed over or under the take. `--listen EXE` names the listener (default as the gate's,
`$MXM_WORKSPACE/tools/mxm-tools/target/release/listen.exe`). Local only: the audio holds the
recordings.
"""

import argparse
import json
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import butter, sosfiltfilt

sys.path.insert(0, str(Path(__file__).resolve().parent))
import drum_gate as g  # noqa: E402

# Big Rusty's recording noise holds still under this, a third octave's mean power in the
# recording's own scale (drum_cells.NOISE_CEILING_DB): slow rings that also hold still stand over it.
NOISE_CEILING_DB = -95.0
# The export's dither in every Big Rusty take: its 8-16 kHz octave over the take's last 0.3 s, mean
# power (newdawn-9a77, 2026-10-23; the ride's 17 s takes hold it still).
DITHER_DB = -95.0
DITHER_HZ = (8000, 16000)
DITHER_S = 0.3


def gain_db(path):
    """How far a gate file was raised from its recording: its end's 8-16 kHz against the dither's."""
    rate, raw = wavfile.read(path)
    x = raw.astype(np.float64)
    if np.issubdtype(raw.dtype, np.integer):
        x /= float(np.iinfo(raw.dtype).max)
    if x.ndim > 1:
        x = x.mean(axis=1)
    stop = len(x) - int(0.01 * rate)
    seg = x[max(0, stop - int((DITHER_S + 1.0) * rate)):stop]
    y = sosfiltfilt(butter(4, DITHER_HZ, "bandpass", fs=rate, output="sos"), seg)[-int(DITHER_S * rate):]
    return 10 * np.log10(np.mean(y ** 2) + 1e-30) - DITHER_DB


def screen(listen, take, model, second, work, noise, map_to=None):
    """The listener's screen of `model` against `take`, `second` the yardstick, Big Rusty's noise read
    where it holds still when `noise`: its JSON."""
    out = Path(work) / "screen.json"
    more = (["--noise-under", str(NOISE_CEILING_DB), "--gain", f"{gain_db(take):.2f}",
             "--take-gain", f"{gain_db(second):.2f}"] if noise else [])
    run = subprocess.run([str(listen), "screen", str(take), str(model), "--take", str(second),
                          "--json", str(out), *more, *(["--map", str(map_to)] if map_to else [])],
                         capture_output=True, text=True, encoding="utf-8")
    if run.returncode != 0:
        raise SystemExit(f"listen screen failed on {model}: {run.stderr.strip()}")
    return json.loads(out.read_text(encoding="utf-8"))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("where", type=Path)
    ap.add_argument("--only", help="these drums, a,b")
    ap.add_argument("--ids", help="these page rows, a,b (a site's gate.json names them)")
    ap.add_argument("--json", type=Path, help="write the readings here")
    ap.add_argument("--listen", type=Path, default=g.LISTEN)
    ap.add_argument("--map", type=Path, help="write each hit's map here")
    a = ap.parse_args()
    if not a.listen.exists():
        raise SystemExit(f"no listener at {a.listen}: cargo build -p mxm-listening --release --bin listen "
                         "in mxm-tools")
    g.lower_priority()
    gate_dir = a.where / "gate" if (a.where / "gate").is_dir() else a.where
    rows = {}
    state = a.where / "gate.json"
    if state.exists():
        for drum, v in json.loads(state.read_text(encoding="utf-8")).items():
            for k, h in enumerate(v["hits"]):
                rows[(drum, k + 1)] = h["id"]
    only = set(a.only.split(",")) if a.only else None
    ids = {int(i) for i in a.ids.split(",")} if a.ids else None
    out = []
    with tempfile.TemporaryDirectory() as work:
        for d in sorted(p for p in gate_dir.iterdir() if p.is_dir()):
            if only and d.name not in only:
                continue
            for mc in sorted(d.glob("[0-9][0-9][0-9]-model-cand.wav")):
                n = mc.name[:3]
                row = rows.get((d.name, int(n)))
                if ids is not None and row not in ids:
                    continue
                tc, mr = d / f"{n}-take-cand.wav", d / f"{n}-model-ref.wav"
                if not (tc.exists() and mr.exists()):
                    continue
                if a.map:
                    a.map.mkdir(parents=True, exist_ok=True)
                s = screen(a.listen, mr, mc, tc, work, noise=d.name.startswith("r"),
                           map_to=a.map / f"{d.name}-{n}.tsv" if a.map else None)
                m, t, why = s["model"], s["takes"] or {}, s["off"]
                out.append({"drum": d.name, "hit": n, "row": row, **s})
                tail = "-" if m["tail_db"] is None else f"{m['tail_db']:+.0f}"
                mark = "OFF " if why else "ok  "
                print(f"{mark}{d.name:16s} {n} row {row if row else '-':>4}  off {m['off_share'] * 100:5.1f}% "
                      f"(takes {t.get('off_share', 0.0) * 100:5.1f}%)  tail {tail:>3} dB  {'; '.join(why)}",
                      flush=True)
    if a.json:
        a.json.write_text(json.dumps(out, indent=1), encoding="utf-8")


if __name__ == "__main__":
    main()
