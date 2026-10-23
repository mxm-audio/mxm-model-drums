"""A drum's patch read and solved where the owner listens: model against take in the windows and
bands his notes were about, the patch's parts rendered alone (the fit's `stems`), and its levels
fitted on them together (the owner, 2026-10-22: "Is it possible to make the measurements and test
more targeted. Like focusing on a travelling window of audio or specific types of sound, or
frequency bands").

The voice is the sum of its parts, each with its place in time and frequency: a metal band is its
table under its curve, a drum table its overtones under one envelope, the tick the strike's first
milliseconds. So a level, a curve point or a decay is that part's stem scaled — a band's by the
ratio of its new envelope to its old, which `Layer.envelope` rebuilds exactly as the synth draws it
(a band's stem so moved met its render within -100 dB, 2026-10-22) — and the whole for any set of
them a weighted sum: no render in the loop.

    python drum_cells.py notes <manifest.tsv> [--checks drum_notes.tsv] [--only ids] [--build DIR]
                               [--fit EXE] [--work DIR] [--hand DIR] [--approved DIR]

`notes`: each of the owner's notes as a check (`drum_notes.tsv`): one strength of one drum, one
measure in the window and band his words were traced to, model against take, with the takes' own
difference as the yardstick. Each check is read on the version he heard when he wrote it and on
the version he approved; a check that does not fail the first and pass the second is a blind
measure, to mend before it judges anything (the owner, 2026-10-12: a note that comes back means a
measure is blind). `--build DIR` reads a third version, a new build of the same drums
(`DIR/<drum>`). Renders are the whole sound only (`stems --parts no`), each layer once, kept in
`--work`.

Local only: the renders and the takes hold the recordings, third-party and research-only.
"""

import argparse
import json
import subprocess
import sys
from pathlib import Path

import numpy as np
from scipy.signal import butter, find_peaks, sosfiltfilt

sys.path.insert(0, str(Path(__file__).resolve().parent))
import drum_gate as g  # noqa: E402

HERE = Path(__file__).resolve().parent
STRENGTHS = {"soft": 0, "middle": 1, "hard": 2}

# The synth's tail past a band's last point: it falls at least this fast, dB/s (`METAL_TAIL_DB_S`).
TAIL_DB_S = 6.0


def read_wav(path):
    return g.read_wav(path)


# --- Stems ------------------------------------------------------------------------------------

class Layer:
    """One layer's render (`stems.json`'s entry): the whole, its parts by name when they were
    rendered, what the metal and tables played, and its takes' files."""

    def __init__(self, root, entry, knot_s):
        self.entry = entry
        self.layer = entry["layer"]
        self.slot = entry["slot"]
        self.rate = entry["rate"]
        self.lead = int(entry["lead_s"] * self.rate)
        self.sign = entry["sign"]
        self.files = entry["files"]
        self.knot_s = np.asarray(knot_s)
        self.metal = entry["metal"]
        self.tables = {t["n"]: t for t in entry["tables"]}
        d = Path(root) / f"L{self.layer}"
        self.whole = read_wav(d / "whole.wav")[0]
        self.parts = {p["name"]: read_wav(d / f"{p['name']}.wav")[0] for p in entry["parts"]}
        self.kinds = {p["name"]: p["kind"] for p in entry["parts"]}

    def band(self, b):
        return self.metal["bands"][b]

    def envelope(self, b, curve_db=None):
        """Band `b`'s level over the render, sample by sample, under `curve_db` (as played if
        none): `MetalBandRun::advance`, each point at its time and geometric between, then the
        tail falling at the last two points' rate, `TAIL_DB_S` at least."""
        band = self.band(b)
        curve = np.asarray(band["curve_db"] if curve_db is None else curve_db, dtype=np.float64)
        n = len(self.whole) - self.lead
        times = np.round(self.knot_s * max(band["stretch"], 0.0) * self.rate).astype(np.int64)
        gains = 10.0 ** (curve / 20.0)
        age = np.arange(n, dtype=np.float64)
        env = np.empty(n)
        for k in range(1, len(times)):
            t0, t1 = times[k - 1], times[k]
            span = max(t1 - t0, 1)
            lo, hi = min(t0, n), min(t1, n)
            if hi > lo:
                ratio = gains[k] / max(gains[k - 1], 1e-300)
                env[lo:hi] = gains[k - 1] * ratio ** ((age[lo:hi] - t0) / span)
        seconds = max((times[-1] - times[-2]) / self.rate, 1e-3)
        slope = min((curve[-1] - curve[-2]) / seconds, -TAIL_DB_S)
        last = min(times[-1], n)
        env[last:] = gains[-1] * 10.0 ** (slope / 20.0 * (age[last:] - times[-1]) / self.rate)
        out = np.zeros(len(self.whole))
        out[self.lead:] = env
        return out


def load(stems_dir):
    """Every layer's render in `stems_dir`, soft to hard."""
    meta = json.loads((Path(stems_dir) / "stems.json").read_text(encoding="utf-8"))
    layers = [Layer(stems_dir, e, meta["knot_s"]) for e in meta["layers"]]
    return sorted(layers, key=lambda l: l.slot)


def render(fit, manifest, drum, version, out, parts=True):
    """`version`'s stems (or its whole alone) into `out`, unless they are there; its layers."""
    if not (Path(out) / "stems.json").exists():
        Path(out).mkdir(parents=True, exist_ok=True)
        args = [str(fit), str(manifest), "stems", "--drum", drum, "--rung", "14", "--from", str(version),
                "--out", str(out)] + ([] if parts else ["--parts", "no"])
        done = subprocess.run(args, capture_output=True, text=True)
        if done.returncode != 0 or not (Path(out) / "stems.json").exists():
            raise RuntimeError(f"stems of {version}: {done.stdout[-400:]}{done.stderr[-400:]}")
    return load(out)


# --- Takes ------------------------------------------------------------------------------------

def manifest_rows(manifest):
    rows = []
    for line in Path(manifest).read_text(encoding="utf-8").splitlines():
        if line.strip() and not line.startswith("#"):
            r = line.split("\t")
            if len(r) >= 6:
                rows.append({"drum": r[0], "point": r[1], "layer": int(r[2]), "take": int(r[3]),
                             "channel": int(r[4]), "path": r[5]})
    return rows


_TAKES = {}


def takes_of(rows, layer, drum, rate):
    """The layer's takes, each from its onset, the later ones matched in body loudness to the
    first; decoded once."""
    key = (drum, layer.layer, rate)
    if key not in _TAKES:
        mine = sorted((r for r in rows if r["drum"] == drum and r["layer"] == layer.layer),
                      key=lambda r: r["take"])
        xs = [g.from_onset(g.decode(r["path"], r["channel"], rate)) for r in mine]
        if xs:
            b0 = g.body(xs[0], rate)
            xs = [xs[0]] + [x * b0 / max(g.body(x, rate), 1e-30) for x in xs[1:]]
        _TAKES[key] = xs
    return _TAKES[key]


def model_of(layer, take):
    """The layer's whole render from its onset, its sign the page's, matched to `take` in body
    loudness as the gate matches it."""
    m = g.from_onset(layer.sign * layer.whole)
    return m * g.body(take, layer.rate) / max(g.body(m, layer.rate), 1e-30)


# --- Measures ---------------------------------------------------------------------------------
# Each reads one sound in one window and band; a check compares the model's reading with the
# take's, and the second take's with the first's for the yardstick.

def band_db(x, rate, lo, hi, t0, t1):
    """The power of `lo`-`hi` Hz over `t0`-`t1` s, dB: a fourth-order Butterworth band-pass, both
    ways, over the sound to just past the window."""
    hi = min(hi, 0.45 * rate)
    end = min(len(x), int((t1 + 0.1) * rate))
    y = sosfiltfilt(butter(4, [lo, hi], btype="band", fs=rate, output="sos"), x[:end])
    seg = y[int(t0 * rate):int(t1 * rate)]
    return 10 * np.log10(np.mean(seg ** 2) + 1e-30) if len(seg) else -300.0


def spectrum(x, rate, t0, t1):
    """The power spectrum of `t0`-`t1` s, Hann, padded to 2^18 or more, dB; and its frequencies."""
    seg = x[int(t0 * rate):int(t1 * rate)]
    w = np.hanning(len(seg))
    n = max(1 << 18, 1 << int(np.ceil(np.log2(max(len(seg), 2)))))
    s = np.abs(np.fft.rfft(seg * w, n)) ** 2 / max(np.sum(w ** 2), 1e-30)
    return np.fft.rfftfreq(n, 1 / rate), 10 * np.log10(s + 1e-30)


def line_pair(m, o, rate, hz, w, t0, t1):
    """The model's strongest line within `w` Hz of `hz` over `t0`-`t1` s, and the take's level at
    it (within the window's resolution): model less take, dB."""
    f, sm = spectrum(m, rate, t0, t1)
    _, so = spectrum(o, rate, t0, t1)
    near = (f >= hz - w) & (f <= hz + w)
    if not near.any():
        return 0.0
    at = f[near][np.argmax(sm[near])]
    res = max(1.5, 2.0 / max(t1 - t0, 1e-3))
    there = (f >= at - res) & (f <= at + res)
    return float(sm[near].max() - so[there].max())


def strike_db(m, o, rate):
    return float(g.strike_highs(m, o, rate))


def low_rate(x, rate, cut=150.0, t1=0.035, halves=3):
    """The low end's first half cycles under `cut` Hz to `t1` s: their mean rate, Hz."""
    y = sosfiltfilt(butter(4, cut, btype="low", fs=rate, output="sos"), x[:int(0.2 * rate)])
    seg = y[:int(t1 * rate)]
    cross = np.where(np.diff(np.signbit(seg)))[0]
    if len(cross) < 2:
        return 0.0
    spans = np.diff(cross[:halves + 1]) / rate
    return float(np.mean(1.0 / (2.0 * spans)))


def beat_db(x, rate, lo, hi, t0, t1):
    """How strongly close lines beat in `lo`-`hi` Hz over `t0`-`t1` s: of each pair of lines 2-16 Hz
    apart, both standing 6 dB over their surroundings, the weaker's level against the strongest
    line there, dB; the strongest such pair (-60 for none)."""
    f, s = spectrum(x, rate, t0, t1)
    k = np.where((f >= lo) & (f <= hi))[0]
    if len(k) < 3:
        return -60.0
    pk, _ = find_peaks(s[k], prominence=6)
    top = s[k].max()
    best = -60.0
    for a, b in zip(pk, pk[1:]):
        if 2.0 <= f[k][b] - f[k][a] <= 16.0:
            best = max(best, min(s[k][a], s[k][b]) - top)
    return float(best)


def rise_db(x, rate, lo, hi, ta, tb):
    """How far `lo`-`hi` Hz rises from window `ta` to window `tb` (each (t0, t1) s), dB."""
    return band_db(x, rate, lo, hi, *tb) - band_db(x, rate, lo, hi, *ta)


def reading(measure, x, o, rate, a):
    """One check's reading of `x` against `o`: dB for every measure but `low`, a percentage."""
    if measure == "band":
        return band_db(x, rate, a["lo"], a["hi"], a["t0"], a["t1"]) - band_db(o, rate, a["lo"], a["hi"], a["t0"], a["t1"])
    if measure == "line":
        return line_pair(x, o, rate, a["hz"], a.get("w", 10.0), a["t0"], a["t1"])
    if measure == "strike":
        return strike_db(x, o, rate)
    if measure == "low":
        rx, ro = low_rate(x, rate, a.get("cut", 150.0), a.get("t1", 0.035)), low_rate(o, rate, a.get("cut", 150.0), a.get("t1", 0.035))
        return 100.0 * (rx / max(ro, 1e-9) - 1.0)
    if measure == "beat":
        return beat_db(x, rate, a["lo"], a["hi"], a["t0"], a["t1"]) - beat_db(o, rate, a["lo"], a["hi"], a["t0"], a["t1"])
    if measure == "rise":
        ta, tb = (a["ta0"], a["ta1"]), (a["tb0"], a["tb1"])
        return rise_db(x, rate, a["lo"], a["hi"], ta, tb) - rise_db(o, rate, a["lo"], a["hi"], ta, tb)
    raise ValueError(f"no measure {measure}")


# --- The cells: model against take on a grid of bands and times ---------------------------------
# Third-octave bands from 25 Hz to 16 kHz, each read over windows doubling from the strike to the
# take's end; a band's windows start once they are long enough to hold it (`CELL_CYCLES` over its
# width), the strike's first milliseconds read by the bands that can. Each window is read in
# `SUB` parts, so a curve's change, a gain that moves within a window, is weighed where it acts.

BAND_CENTRES = 25.0 * 2.0 ** (np.arange(0, 30) / 3.0)
CELL_EDGES_S = [0.0, 0.002, 0.005, 0.01, 0.02, 0.04, 0.08, 0.16, 0.32, 0.64, 1.28, 2.56, 5.12, 10.24]
CELL_CYCLES = 2.0
SUB = 4
# The loudness match's windows: the gate's body (`drum_gate.body`), 5 ms over the first second.
BODY_S = 0.005
# The take's hiss, read from its end backwards (`hiss_of`, the solve's `hiss`) and taken out of its
# cells: Big Rusty's takes' ends hold the 16-bit export's shaped dither, the same in every file.
HISS_S = 0.5
HISS_FRAME_S = 0.1
HISS_GUARD_S = 0.01
HISS_SURE = 2.0
HISS_AHEAD_S = 0.5
# Where the take holds next to nothing but its hiss, the model stands this far under it (the solve's
# `HISS_UNDER_DB`).
HISS_UNDER_DB = 10.0
# A cell within this of its hiss holds next to nothing else (the solve's `HISS_CLEAR_DB`).
HISS_CLEAR_DB = 3.0
# The drum's fall under the hiss is carried on no deeper than this under it (`HISS_DEEP_DB`).
HISS_DEEP_DB = 40.0
# The fall under the hiss is carried on no faster than this, dB a second (`HISS_FALL_DB_S`).
HISS_FALL_DB_S = 20.0
# The recording's noise while the drum sounds, where a band first holds still after the strike, under
# a ceiling (dBFS): the takes fade out, their ends holding only the dither (the solve's `NOISE_*`).
NOISE_FROM_S = 0.1
NOISE_FLAT_S = 0.6
NOISE_FLAT_DB_S = 3.0
NOISE_CEILING_DB = -95.0


def bands_for(rate):
    """The third-octave bands, (lo, hi) Hz, under 0.45 of the rate."""
    out = []
    for c in BAND_CENTRES:
        lo, hi = c * 2 ** (-1 / 6), c * 2 ** (1 / 6)
        if hi < 0.45 * rate:
            out.append((lo, hi))
    return out


def windows_for(lo, hi, end):
    """A band's windows, (t0, t1) s, to `end`: the grid's, the early ones merged until each is
    `CELL_CYCLES` over the band's width long."""
    least = CELL_CYCLES / (hi - lo)
    edges = [t for t in CELL_EDGES_S if t < end] + [end]
    out, start = [], edges[0]
    for t in edges[1:]:
        if t - start >= least or t == edges[-1]:
            out.append((start, t))
            start = t
    return out


def band_pass(x, rate, lo, hi):
    return sosfiltfilt(butter(4, [lo, min(hi, 0.45 * rate)], btype="band", fs=rate, output="sos"), x)


def cell_powers(x, rate, end):
    """`x`'s mean power in every cell: {band index: [power per window]}, and the windows."""
    out, grid = {}, {}
    for b, (lo, hi) in enumerate(bands_for(rate)):
        wins = windows_for(lo, hi, end)
        y = band_pass(x[:int(end * rate) + 1], rate, lo, hi)
        out[b] = np.array([np.mean(y[int(a * rate):max(int(c * rate), int(a * rate) + 1)] ** 2) for a, c in wins])
        grid[b] = wins
    return out, grid


# --- The solve: the patch's levels fitted on its stems ----------------------------------------

# Lines of a band closer than its ring can part are one part, with one trim: under a band falling
# fast, two lines a few hertz apart are nearly one wave, and fitted apart they took huge amplitudes
# of opposite sign, which a trim on one then set free: the snare edge's soft hit, solved, was
# predicted 130 dB louder late than it rendered (2026-10-22). Two lines are parted where they stand
# `PART_CYCLES` over the band's ring apart (its time within `RING_SPAN_DB` of its loudest); the fit
# drops what its singular values cannot hold (`PART_RCOND`).
PART_CYCLES = 2.0
RING_SPAN_DB = 30.0
PART_RCOND = 1e-3


def line_groups(lines, env, rate):
    """The band's lines in groups no wider apart than its ring can part, each a list of lines."""
    level = 20 * np.log10(np.maximum(env, 1e-300))
    rings = max(np.count_nonzero(level >= level.max() - RING_SPAN_DB) / rate, 0.01)
    apart = PART_CYCLES / rings
    groups = []
    for line in sorted(lines, key=lambda l: l["plays_hz"]):
        if groups and line["plays_hz"] - groups[-1][-1]["plays_hz"] < apart:
            groups[-1].append(line)
        else:
            groups.append([line])
    return groups


class Parts:
    """One layer's parts from their stems, cut where the whole begins (its onset), its sign the
    page's: each band less its exact lines, each group of exact lines (`line_groups`, projected from
    its band's stem under the band's envelope, at the frequencies its table plays them), each table
    line, the tick and the rest."""

    def __init__(self, layer, end_s):
        self.layer = layer
        rate = layer.rate
        start = g.onset(layer.whole)
        n = min(len(layer.whole) - start, int(end_s * rate))
        self.rate, self.start, self.n = rate, start, n
        cut = lambda y: layer.sign * y[start:start + n]
        self.y, self.kind, self.ref = [], [], []
        lines_by_band = {}
        for line in layer.metal["lines"]:
            lines_by_band.setdefault(line["band"], []).append(line)
        t = (np.arange(len(layer.whole)) - layer.lead) / rate
        for name, stem in layer.parts.items():
            kind = layer.kinds[name]
            if kind == "band":
                b = int(name.split("-")[1])
                env = layer.envelope(b)
                residual = stem.copy()
                lines = lines_by_band.get(b, [])
                if lines:
                    groups = line_groups(lines, env[layer.lead:], rate)
                    basis, owner = [], []
                    for gi, group in enumerate(groups):
                        for line in group:
                            w = 2 * np.pi * line["plays_hz"] * t
                            basis += [env * np.cos(w), env * np.sin(w)]
                            owner += [gi, gi]
                    a = np.stack(basis, axis=1)[layer.lead:]
                    coef, *_ = np.linalg.lstsq(a, stem[layer.lead:], rcond=PART_RCOND)
                    owner = np.array(owner)
                    for gi, group in enumerate(groups):
                        part = np.zeros_like(stem)
                        cols = owner == gi
                        part[layer.lead:] = a[:, cols] @ coef[cols]
                        residual -= part
                        self.y.append(cut(part))
                        self.kind.append("line")
                        self.ref.append((b, tuple(l["index"] for l in group)))
                self.y.append(cut(residual))
                self.kind.append("band")
                self.ref.append((b, None))
            elif kind == "table":
                nk = tuple(int(v) for v in name.split("-")[1:])
                self.y.append(cut(stem))
                self.kind.append("table")
                self.ref.append(nk)
            else:
                self.y.append(cut(stem))
                self.kind.append(kind)
                self.ref.append(None)
        # Each part's band's envelope over the cut, for a curve point's change.
        self.t = t[start:start + n]

    def whole(self, gains=None):
        if gains is None:
            return np.sum(self.y, axis=0)
        return np.sum([gain * y for gain, y in zip(gains, self.y)], axis=0)


class Grid:
    """The cells' cross-powers of a layer's parts, so a cell's power for any gains is a small sum:
    for each band, the parts with power in it, and each pair's mean product over every sub-window;
    likewise over the body's 5 ms windows."""

    def __init__(self, parts, end_s, floor_db=-60.0):
        rate = parts.rate
        self.bands = bands_for(rate)
        self.members, self.cross, self.subs, self.wins = {}, {}, {}, {}
        body_n = int(min(1.0, end_s) / BODY_S)
        self.body_cross = {}
        filtered = {}
        for b, (lo, hi) in enumerate(self.bands):
            ys = [band_pass(y, rate, lo, hi) for y in parts.y]
            pw = np.array([np.mean(y ** 2) for y in ys])
            keep = [p for p in range(len(ys)) if pw[p] > pw.max() * 10 ** (floor_db / 10) and pw[p] > 0]
            if not keep:
                continue
            filtered[b] = (keep, ys)
            wins = windows_for(lo, hi, end_s)
            subs = []
            for a, c in wins:
                for k in range(SUB):
                    subs.append((a + (c - a) * k / SUB, a + (c - a) * (k + 1) / SUB))
            m = np.stack([ys[p] for p in keep])
            idx = [(int(a * rate), max(int(c * rate), int(a * rate) + 1)) for a, c in subs]
            cross = np.empty((len(subs), len(keep), len(keep)))
            for s, (i0, i1) in enumerate(idx):
                seg = m[:, i0:i1]
                cross[s] = seg @ seg.T / (i1 - i0)
            body = np.empty((body_n, len(keep), len(keep)))
            w = int(BODY_S * rate)
            for s in range(body_n):
                seg = m[:, s * w:(s + 1) * w]
                body[s] = seg @ seg.T / w
            self.members[b], self.cross[b], self.subs[b], self.wins[b] = keep, cross, subs, wins
            self.body_cross[b] = body
        self.body_n = body_n

    def powers(self, gain_at):
        """Each band's power per window and the body's 5 ms powers, for gains `gain_at(part, t)`
        (an array over the parts, at time t)."""
        out = {}
        body = np.zeros(self.body_n)
        for b, keep in self.members.items():
            subs = self.subs[b]
            gs = np.array([gain_at(keep, 0.5 * (a + c)) for a, c in subs])
            p = np.einsum("si,sij,sj->s", gs, self.cross[b], gs)
            out[b] = p.reshape(len(self.wins[b]), SUB).mean(axis=1)
            gb = np.array([gain_at(keep, (s + 0.5) * BODY_S) for s in range(self.body_n)])
            body += np.einsum("si,sij,sj->s", gb, self.body_cross[b], gb)
        return out, body


def body_of(window_powers):
    """`drum_gate.body` from the 5 ms windows' powers: the mean of those within 20 dB of the
    loudest, as an RMS."""
    p = np.asarray(window_powers)
    return float(np.sqrt(p[p >= 0.01 * p.max()].mean()))


def envelope_weights(layer, b, times):
    """Band `b`'s level in dB at `times` (s from the strike) as weights on its curve's points, and a
    constant: the synth's law (`Layer.envelope`) is straight in dB between points and falls past the
    last at the last two's slope, `TAIL_DB_S` at least, so a point's change moves the level by its
    weight. Returns (H, c): level = H @ curve + c."""
    band = layer.band(b)
    curve = np.asarray(band["curve_db"], dtype=np.float64)
    knots = layer.knot_s * max(band["stretch"], 0.0)
    t = np.asarray(times, dtype=np.float64)
    h = np.zeros((len(t), len(knots)))
    c = np.zeros(len(t))
    for i, x in enumerate(t):
        if x <= knots[0]:
            h[i, 0] = 1.0
        elif x < knots[-1]:
            k = int(np.searchsorted(knots, x, side="right"))
            span = max(knots[k] - knots[k - 1], 1e-9)
            u = (x - knots[k - 1]) / span
            h[i, k - 1], h[i, k] = 1.0 - u, u
        else:
            gap = max(knots[-1] - knots[-2], 1e-3)
            past = x - knots[-1]
            if (curve[-1] - curve[-2]) / gap <= -TAIL_DB_S:
                h[i, -1], h[i, -2] = 1.0 + past / gap, -past / gap
            else:
                h[i, -1], c[i] = 1.0, -TAIL_DB_S * past
    return h, c


# The solve's rules, each a lesson of the hand (`docs/hand-tuning-a-drum.md`):
# - a cell counts beyond the takes' own difference there, plus `CELL_TOL_DB`, at most
#   `CELL_TOL_MAX_DB`; one quieter than its band's loudest by `CELL_SPAN_DB` counts only if the model
#   stands over it;
# - the strike's cells (to `ATTACK_S`) weigh `ATTACK_WEIGHT` (the attack wins where it and the ring
#   disagree: "the attack is a bit off", "a more powerful attack on the original");
# - an exact line's trim never stands over `TRIM_CAP_DB`: lines raised to fill the gate's "lacks"
#   were the bells, dings and gongs (311 of 332 trims the hand changed were lowered, median 10 dB);
# - no lever rises more than `RAISE_CAP_DB`, nor a band's point more than `POINT_RAISE_DB` (the
#   hand's `cap()`); a softer reading's table line never rises over its table's strongest there (a
#   raised line in a softer reading was "a body at the wrong pitch");
# - a line may not stand over the take at its pitch by more than `LINE_TOL_DB` and the takes' own
#   difference, in the strike and the ring (`LINE_WINDOWS`);
# - where the take is down to the recording's hiss (`drum_gate.hiss_bands`), the model stands
#   `drum_gate.FLOOR_UNDER_DB` under it.
CELL_TOL_DB = 1.5
CELL_TOL_MAX_DB = 12.0
CELL_SPAN_DB = 40.0
ATTACK_S = 0.08
ATTACK_WEIGHT = 2.0
TRIM_CAP_DB = 6.0
RAISE_CAP_DB = 12.0
POINT_RAISE_DB = 15.0
LOWER_DB = 40.0
LINE_TOL_DB = 6.0
LINE_SPAN_DB = 40.0
LINE_WINDOWS = [(0.0, 0.06), (0.01, 0.25), (0.1, 1.1)]
LINE_WEIGHT = 1.0
SMALL = 1e-3
KEEP_DB = 1.0
MATCH_FREE_DB = 6.0
MATCH_WEIGHT = 100.0
CHANGE_COST = 2.0


def narrow_power(x, rate, hz, t0, t1, res=None):
    """The mean power of `x` within `res` Hz of `hz` over `t0`-`t1` s, from a Hann spectrum: a
    sine's own mean power, whoever reads it."""
    seg = x[int(t0 * rate):int(t1 * rate)]
    if len(seg) < 16:
        return 0.0
    w = np.hanning(len(seg))
    n = max(1 << 16, 1 << int(np.ceil(np.log2(len(seg)))) + 1)
    s = np.abs(np.fft.rfft(seg * w, n)) ** 2
    f = np.fft.rfftfreq(n, 1 / rate)
    res = res or max(1.5, 2.0 / (t1 - t0))
    return float(2.0 * s[(f >= hz - res) & (f <= hz + res)].sum() / (n * np.sum(w ** 2)))


class Solve:
    """One layer's levels fitted to its take on its stems (the module's method): its levers, the
    cells and lines they are judged on, and the edits that set them."""

    def __init__(self, layer, takes, named, say=print):
        self.layer, self.say = layer, say
        o = takes[0]
        end = min(len(o) / layer.rate, (len(layer.whole) - layer.lead) / layer.rate) - 0.01
        self.parts = Parts(layer, end)
        p = self.parts
        end = min(end, p.n / p.rate)
        self.grid = Grid(p, end)
        self.offset = (p.start - layer.lead) / p.rate
        # The levers: each band's points, each exact line's trim, each table line, the tick.
        self.levers, lo, hi = [], [], []
        own = {}
        metal = layer.metal
        trims = {line["index"]: line["trim_db"] for line in metal["lines"]}
        for b in range(len(metal["bands"])):
            if any(k == "band" and r[0] == b for k, r in zip(p.kind, p.ref)):
                times = layer.knot_s * max(layer.band(b)["stretch"], 0.0)
                for k in range(len(times)):
                    if k == 0 or times[k - 1] < end:
                        self.levers.append(("point", b, k))
                        lo.append(-LOWER_DB)
                        hi.append(POINT_RAISE_DB)
        tables = layer.tables
        for j, (kind, ref) in enumerate(zip(p.kind, p.ref)):
            if kind == "line":
                trim = max(trims[i] for i in ref[1])
                own[j] = len(self.levers)
                self.levers.append(("trim", ref[1]))
                lo.append(-LOWER_DB)
                hi.append(min(RAISE_CAP_DB, TRIM_CAP_DB - trim))
            elif kind == "table":
                n, k = ref
                t = tables[n]
                levels = {o_["k"]: 20 * np.log10(max(o_["level"], 1e-12)) + o_.get("reading_db", 0.0) for o_ in t["overtones"]}
                own[j] = len(self.levers)
                self.levers.append(("table", n, k))
                lo.append(-LOWER_DB)
                if layer.slot == 2:
                    top = -float(named.get(f"t{n}o{k}_db", 0.0))
                else:
                    top = max(levels.values()) - levels[k]
                hi.append(min(RAISE_CAP_DB, max(top, 0.0)))
            elif kind == "tick":
                own[j] = len(self.levers)
                self.levers.append(("tick",))
                lo.append(-LOWER_DB)
                hi.append(6.0)
        # A line raised far over the cap comes down further than the others may go.
        self.bounds = [(min(a, b), b) for a, b in zip(lo, hi)]
        self.own = own
        # Each part's band, for a curve point's change.
        self.band_of = {j: r[0] for j, (k, r) in enumerate(zip(p.kind, p.ref)) if k in ("band", "line")}
        self.point_at = {(lv[1], lv[2]): i for i, lv in enumerate(self.levers) if lv[0] == "point"}
        knots = len(layer.knot_s)
        self.point_idx = {}
        for b in {lv[1] for lv in self.levers if lv[0] == "point"}:
            self.point_idx[b] = np.array([self.point_at.get((b, k), -1) for k in range(knots)])
        # The take's cells and their tolerance (a second take against the first).
        rate = p.rate
        tc, grid = cell_powers(o, rate, end)
        t2 = cell_powers(takes[1], rate, end)[0] if len(takes) > 1 else None
        self.take, self.tol, self.weight, self.oneway = {}, {}, {}, {}
        for b in self.grid.members:
            td = 10 * np.log10(tc[b] + 1e-30)
            tol = np.full(len(td), 3.0) if t2 is None else np.minimum(np.abs(10 * np.log10(t2[b] + 1e-30) - td) + CELL_TOL_DB, CELL_TOL_MAX_DB)
            wins = self.grid.wins[b]
            self.take[b] = td
            self.tol[b] = tol
            self.weight[b] = np.array([ATTACK_WEIGHT if a < ATTACK_S else 1.0 for a, _ in wins])
            self.oneway[b] = td < td.max() - CELL_SPAN_DB
        # Where the take is down to the recording's hiss: the model under it.
        self.hiss = {}
        for (hlo, hhi), (_, down) in g.hiss_bands(o, o, rate).items():
            for b, (blo, bhi) in enumerate(self.grid.bands):
                if b in self.grid.members and blo >= hlo and bhi <= hhi:
                    self.hiss[b] = np.array([a >= down + g.HISS_AFTER_S for a, _ in self.grid.wins[b]])
        self.body_take = g.body(o, rate)
        self.body0 = g.body(p.whole(), rate)
        self.match0 = None
        # The lines: each line part's own power over the line windows, and the take's at its pitch.
        self.lines = []
        for j, kind in enumerate(p.kind):
            if kind not in ("line", "table"):
                continue
            hz, half = self.hz_of(j)
            for (a, c) in LINE_WINDOWS:
                if c > end:
                    continue
                res = half + max(1.5, 2.0 / (c - a))
                mine = narrow_power(p.y[j], rate, hz, a, c, res)
                take = narrow_power(o, rate, hz, a, c, res)
                take2 = narrow_power(takes[1], rate, hz, a, c, res) if len(takes) > 1 else take
                if mine <= 0:
                    continue
                subs = [a + (c - a) * (s + 0.5) / 8 for s in range(8)]
                self.lines.append({"part": j, "hz": hz, "win": (a, c), "mine": mine, "take": take,
                                   "tol": abs(10 * np.log10((take2 + 1e-30) / (take + 1e-30))), "subs": subs})
        if self.lines:
            for w in LINE_WINDOWS:
                inw = [ln for ln in self.lines if ln["win"] == w]
                if inw:
                    top = max(ln["mine"] for ln in inw)
                    for ln in inw:
                        ln["heard"] = ln["mine"] > top * 10 ** (-LINE_SPAN_DB / 10)
        self.lines = [ln for ln in self.lines if ln.get("heard")]
        self._weights()

    def hz_of(self, j):
        """A line part's pitch and half its width, Hz: a group's middle and spread."""
        kind, ref = self.parts.kind[j], self.parts.ref[j]
        if kind == "line":
            hz = [l["plays_hz"] for l in self.layer.metal["lines"] if l["index"] in ref[1]]
            return 0.5 * (min(hz) + max(hz)), 0.5 * (max(hz) - min(hz))
        n, k = ref
        return next(o["hz"] for o in self.layer.tables[n]["overtones"] if o["k"] == k), 0.0

    def _weights(self):
        """Each band's envelope weights at the grid's sub-windows, the body's windows and the lines'."""
        times = {}
        for gb, subs in self.grid.subs.items():
            times[("grid", gb)] = [self.offset + 0.5 * (a + c) for a, c in subs]
        times[("body",)] = [self.offset + (s + 0.5) * BODY_S for s in range(self.grid.body_n)]
        for i, ln in enumerate(self.lines):
            times[("line", i)] = [self.offset + t for t in ln["subs"]]
        self.n_times = {key: len(ts) for key, ts in times.items()}
        self.Hs = {b: {key: envelope_weights(self.layer, b, ts)[0] for key, ts in times.items()}
                   for b in self.point_idx}

    def gains(self, x, key, members):
        """The members' gains at `key`'s times: each its own lever's, times its band's envelope moved
        by its points' changes."""
        g_ = np.ones((self.n_times[key], len(members)))
        moved = {}
        for jj, j in enumerate(members):
            if j in self.own:
                g_[:, jj] *= 10 ** (x[self.own[j]] / 20)
            b = self.band_of.get(j)
            if b is not None and b in self.Hs:
                if b not in moved:
                    idx = self.point_idx[b]
                    dx = np.where(idx >= 0, x[np.maximum(idx, 0)], 0.0)
                    moved[b] = 10 ** (self.Hs[b][key] @ dx / 20)
                g_[:, jj] *= moved[b]
        return g_, None

    def evaluate(self, x, grad=True):
        """The objective and its gradient over the levers."""
        x = np.asarray(x, dtype=np.float64)
        G = self.grid
        nl = len(self.levers)
        gsum = np.zeros(nl)
        ln10 = np.log(10) / 20
        cells = {}
        # The body (the loudness match): its 5 ms windows' powers.
        body_p = np.zeros(G.body_n)
        body_u = {}
        for b, keep in G.members.items():
            gb, _ = self.gains(x, ("body",), keep)
            cg = np.einsum("sij,sj->si", G.body_cross[b], gb)
            body_p += np.einsum("si,si->s", gb, cg)
            body_u[b] = (gb, cg)
        sel = body_p >= 0.01 * body_p.max()
        body = np.sqrt(body_p[sel].mean())
        match = 20 * np.log10(self.body_take / max(body, 1e-30))
        total, dmatch = 0.0, 0.0
        sub_v = {}
        for b, keep in G.members.items():
            gs, _ = self.gains(x, ("grid", b), keep)
            cg = np.einsum("sij,sj->si", G.cross[b], gs)
            ps = np.einsum("si,si->s", gs, cg)
            pw = ps.reshape(len(G.wins[b]), SUB).mean(axis=1)
            d = 10 * np.log10(pw + 1e-30) + match - self.take[b]
            cells[b] = d
            tol = self.tol[b]
            if b in self.hiss:
                d = np.where(self.hiss[b], d + g.FLOOR_UNDER_DB, d)
            over = np.maximum(d - tol, 0.0)
            under = np.where(self.oneway[b] | self.hiss.get(b, np.zeros(len(d), bool)), 0.0, np.maximum(-d - tol, 0.0))
            w = self.weight[b]
            total += float(np.sum(w * (over ** 2 + under ** 2)))
            dphi = w * 2 * (over - under)
            if grad:
                # d(cell dB)/d(power) = 10/ln10 / P; per sub: mean over SUB.
                v = np.repeat(dphi * (10 / np.log(10)) / np.maximum(pw, 1e-30) / SUB, SUB)
                sub_v[b] = (v, gs, cg)
                dmatch += float(np.sum(dphi))
        # The lines: each heard line's power against the take's at its pitch, one way.
        line_terms = []
        for i, ln in enumerate(self.lines):
            j = ln["part"]
            gl, _ = self.gains(x, ("line", i), [j])
            r2 = float(np.mean(gl[:, 0] ** 2))
            mine = ln["mine"] * r2
            d = 10 * np.log10(mine + 1e-30) + match - 10 * np.log10(ln["take"] + 1e-30)
            over = max(d - LINE_TOL_DB - ln["tol"], 0.0)
            total += LINE_WEIGHT * over ** 2
            if grad and over > 0:
                line_terms.append((i, j, gl[:, 0], LINE_WEIGHT * 2 * over * (10 / np.log(10)) / max(mine, 1e-30)))
                dmatch += LINE_WEIGHT * 2 * over
        # The match held near where it was: lowering every part costs nothing once the match lifts
        # them back, and solved so, the snare edge's, the 18-inch tom mallet's hard and the 15-inch
        # tom rim click's soft matches moved 30-43 dB, raised lines passing their caps that way and
        # every error of the lines' split from their bands magnified as much (2026-10-22).
        if self.match0 is None:
            self.match0 = match
        drift = match - self.match0
        over_match = max(abs(drift) - MATCH_FREE_DB, 0.0)
        total += MATCH_WEIGHT * over_match ** 2
        dmatch += MATCH_WEIGHT * 2 * over_match * np.sign(drift)
        # Every change costs a little (smooth in |x|): a lever moves where it buys an audible cell.
        total += CHANGE_COST * float(np.sum(np.sqrt(x ** 2 + 0.25)))
        if not grad:
            return total, cells, match
        gsum += CHANGE_COST * x / np.sqrt(x ** 2 + 0.25)

        def spread(key, members, u, v):
            """Add Σ_s v_s Σ_j u_sj d(ln g_sj)/dx (u_sj = g_sj (C g)_sj, the power's half-derivative
            per ln-gain) to the gradient."""
            w = (u * v[:, None]) * 2 * ln10
            for jj, j in enumerate(members):
                if j in self.own:
                    gsum[self.own[j]] += w[:, jj].sum()
                b = self.band_of.get(j)
                if b is not None and b in self.Hs:
                    hw = self.Hs[b][key].T @ w[:, jj]
                    for k, val in enumerate(hw):
                        i = self.point_at.get((b, k))
                        if i is not None:
                            gsum[i] += val
        for b, (v, gs, cg) in sub_v.items():
            spread(("grid", b), G.members[b], gs * cg, v)
        # The match: match = 20 log10(body_take) - 10 log10(mean selected body power); its share of
        # every cell's and line's derivative.
        vb = np.zeros(G.body_n)
        vb[sel] = -dmatch * (10 / np.log(10)) / (body ** 2) / sel.sum()
        for b, (gb, cg) in body_u.items():
            spread(("body",), G.members[b], gb * cg, vb)
        for i, j, gl, coef in line_terms:
            ln = self.lines[i]
            # d(mine)/d(ln g) = 2 mine at each sub, averaged.
            u = (ln["mine"] * gl ** 2 / len(gl))[:, None]
            spread(("line", i), [j], u, np.full(len(gl), coef))
        return total, gsum

    def run(self):
        """The levers fitted, then fitted again with every change under `KEEP_DB` held at none (a
        lever forced by its bound, a raised line brought to the cap, is kept): the edits a hand can
        read, few and each worth hearing."""
        from scipy.optimize import minimize
        lo = np.array([b[0] for b in self.bounds])
        hi = np.array([b[1] for b in self.bounds])
        x0 = np.clip(np.zeros(len(self.levers)), lo, hi)
        before, _, match0 = self.evaluate(x0, grad=False)
        fit = lambda x, bounds: minimize(lambda v: self.evaluate(v), x, jac=True, method="L-BFGS-B",
                                         bounds=bounds, options={"maxiter": 300})
        res = fit(x0, list(zip(lo, hi)))
        small = (np.abs(res.x) < KEEP_DB) & (lo <= 0) & (hi >= 0)
        held = [(0.0, 0.0) if s else b for s, b in zip(small, zip(lo, hi))]
        res = fit(np.where(small, 0.0, res.x), held)
        self.x = res.x
        after, cells, match = self.evaluate(res.x, grad=False)
        moved = int(np.count_nonzero(np.abs(res.x) >= 0.3))
        self.say(f"  layer {self.layer.layer}: {moved} of {len(self.levers)} levers moved, objective {before:.0f}"
                 f" -> {after:.0f}, the loudness match {match0:+.1f} -> {match:+.1f} dB")
        return res.x

    def edits(self, x, named, hard_tables=None):
        """The levers as `drum_hand.py` edits for this layer's reading; a hard table line's change
        is given back to the softer readings by their caller (`hard_tables`: {(n, k): dB})."""
        slot = self.layer.slot
        out = []
        for lv, v in zip(self.levers, x):
            if lv[0] == "table":
                v = v - (hard_tables or {}).get((lv[1], lv[2]), 0.0) if slot < 2 else v
            if abs(v) < 0.3:
                continue
            if lv[0] == "point":
                out.append(f"band:{slot}:{lv[1]}:{lv[2]}={v:.1f}")
            elif lv[0] == "trim":
                out += [f"trim:{slot}:{i}={v:.1f}" for i in lv[1]]
            elif lv[0] == "table":
                n, k = lv[1], lv[2]
                out.append(f"add:t{n}o{k}_db={v:.2f}" if slot == 2 else f"sline:{slot}:{n - 1}:{k - 1}={v:.2f}")
            elif lv[0] == "tick":
                out.append(f"tick:{slot}={v:.1f}")
        return out


# --- The owner's notes as checks ----------------------------------------------------------------

def read_checks(path):
    """`drum_notes.tsv`: id, drum, strength, measure, args (k=v,…), expect (over, under or both),
    limit, the version noted (under `--hand`), the approved patch's name, and his words."""
    out = []
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        r = line.split("\t")
        args = {k: float(v) for k, v in (p.split("=") for p in r[4].split(",") if p)}
        out.append({"id": r[0], "drum": r[1], "strength": r[2], "measure": r[3], "args": args,
                    "expect": r[5], "limit": float(r[6]), "noted": r[7], "approved": r[8], "words": r[9]})
    return out


def verdict(value, allowed, expect):
    if expect == "over":
        return value <= allowed
    if expect == "under":
        return value >= -allowed
    return abs(value) <= allowed


def check(c, layers, rows):
    """`c` read on one version's layers: (the model's reading, the takes' own, whether it passes)."""
    slot = STRENGTHS[c["strength"]]
    layer = next((l for l in layers if l.slot == slot), None)
    if layer is None:
        return None
    takes = takes_of(rows, layer, c["drum"], layer.rate)
    if not takes:
        return None
    o = takes[0]
    m = model_of(layer, o)
    value = reading(c["measure"], m, o, layer.rate, c["args"])
    spread = abs(reading(c["measure"], takes[1], o, layer.rate, c["args"])) if len(takes) > 1 else 0.0
    return value, spread, bool(verdict(value, c["limit"] + spread, c["expect"]))


def notes(args):
    g.lower_priority()
    rows = manifest_rows(args.manifest)
    checks = read_checks(args.checks)
    if args.only:
        keep = set(args.only.split(","))
        checks = [c for c in checks if c["id"] in keep or c["drum"] in keep]
    work = Path(args.work)
    blind = 0
    for c in checks:
        versions = [("noted", args.hand / c["noted"])]
        if c["approved"] != "-":
            versions.append(("approved", args.approved / c["approved"]))
        if args.build:
            versions.append(("build", args.build / c["drum"]))
        said = []
        results = {}
        for tag, v in versions:
            if not (v / c["drum"] / "fit-named.tsv").exists():
                said.append(f"{tag}: missing")
                continue
            kept = work / (f"build-{args.build.name}" if tag == "build" else tag) / v.name / c["drum"]
            layers = render(args.fit, args.manifest, c["drum"], v, kept, parts=False)
            r = check(c, layers, rows)
            if r is None:
                said.append(f"{tag}: no layer")
                continue
            results[tag] = r
            unit = "%" if c["measure"] == "low" else " dB"
            said.append(f"{tag} {r[0]:+.1f}{unit} ({'pass' if r[2] else 'FAIL'})")
        separates = not bool(results.get("noted", (0, 0, True))[2]) and bool(results.get("approved", (0, 0, True))[2])
        if "approved" in results and not separates:
            blind += 1
        mark = "ok   " if separates else ("BLIND" if "approved" in results else "     ")
        print(f"{mark} {c['id']:<22} {c['drum']} {c['strength']:<6} {c['measure']:<6} limit {c['limit']:g}"
              f" ±{max((r[1] for r in results.values()), default=0):.1f}: " + "; ".join(said))
        print(f"      {c['words']}")
    print(f"\n{len(checks)} checks, {blind} blind (not failing the version noted and passing the one approved)")
    return 1 if blind else 0


def read_named(path):
    out = {}
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#") and "\t" in line:
            k, v = line.split("\t", 1)
            try:
                out[k] = float(v)
            except ValueError:
                pass
    return out


def hiss_of(take, rate):
    """Each band's hiss in `take`, a power as the cells read it: the solve's (`solve.rs` `hiss`), its
    last `HISS_S` read from the end backwards, less what it would fall in `HISS_AHEAD_S` more where
    it still falls beyond `HISS_SURE` times its frames' own noise. {band index: power}."""
    frame, frames = int(HISS_FRAME_S * rate), round(HISS_S / HISS_FRAME_S)
    stop = len(take) - int(HISS_GUARD_S * rate)
    start = stop - frames * frame
    out = {}
    for b, (lo, hi) in enumerate(bands_for(rate)):
        if start < ATTACK_S * rate:
            out[b] = 0.0
            continue
        lead = max(start - int(rate), 0)
        y = band_pass(take[lead:stop], rate, lo, hi)[start - lead:]
        p = (y[:frames * frame].reshape(frames, frame) ** 2).mean(axis=1)
        t = np.arange(frames) * HISS_FRAME_S
        slope = np.polyfit(t, 10 * np.log10(p + 1e-30), 1)[0]
        noise = 10 / np.log(10) / np.sqrt(max((hi - lo) * HISS_FRAME_S, 1.0)) / np.sqrt(np.sum((t - t.mean()) ** 2))
        fall = max(-slope - HISS_SURE * noise, 0.0)
        out[b] = float(p.mean() * 10 ** (-fall * HISS_AHEAD_S / 10))
    return out


def recording_noise(take, rate):
    """Each band's recording noise in `take`, a power, where it first holds still after the strike
    under `NOISE_CEILING_DB` (the solve's `recording_noise`); None where it never does."""
    frame, span = int(HISS_FRAME_S * rate), round(NOISE_FLAT_S / HISS_FRAME_S)
    stop = len(take) - int(HISS_GUARD_S * rate)
    first = round(NOISE_FROM_S / HISS_FRAME_S)
    t = np.arange(span) * HISS_FRAME_S
    spread = np.sum((t - t.mean()) ** 2)
    out = {}
    for b, (lo, hi) in enumerate(bands_for(rate)):
        out[b] = None
        n = stop // frame
        if n < first + span:
            continue
        p = (band_pass(take[:stop], rate, lo, hi)[:n * frame].reshape(n, frame) ** 2).mean(axis=1)
        db = 10 * np.log10(p + 1e-30)
        allow = min(HISS_SURE * 10 / np.log(10) / np.sqrt(max((hi - lo) * HISS_FRAME_S, 1.0)) / np.sqrt(spread),
                    NOISE_FLAT_DB_S)
        for k in range(first, n - span + 1):
            d = db[k:k + span]
            slope = np.sum((t - t.mean()) * (d - d.mean())) / spread
            mean = p[k:k + span].mean()
            if abs(slope) <= allow and 10 * np.log10(mean + 1e-30) <= NOISE_CEILING_DB:
                out[b] = float(mean)
                break
    return out


def drum_noise(firsts, rate):
    """A drum's recording noise, each band's quietest over its strengths' first takes."""
    out = {}
    for x in firsts:
        for b, v in recording_noise(x, rate).items():
            if v is not None:
                out[b] = v if out.get(b) is None else min(out[b], v)
    return out


def misses(m, take, rate, hiss=True, noise=None):
    """How far `m` (from its onset, matched to the take) stands from its take over the cells, beyond
    `CELL_TOL_DB`: the root mean square of the excess over the cells the take sounds in, dB. A model
    is read against the drum's part of the take, its hiss out (`hiss_of`), and where that is lost in
    the hiss, one way, against `HISS_UNDER_DB` under the hiss and the drum's fall carried on from its
    last two cells clear of it (the solve's rule); another take, which holds its own hiss, against
    the take whole (`hiss=False`). `noise`, the drum's (`drum_noise`), stands for the hiss where more."""
    end = min(len(m), len(take)) / rate - 0.01
    mc, _ = cell_powers(m, rate, end)
    tc, grid = cell_powers(take, rate, end)
    floor = hiss_of(take, rate) if hiss else {b: 0.0 for b in mc}
    if hiss and noise:
        floor = {b: max(v, noise.get(b) or 0.0) for b, v in floor.items()}
    under = 10 ** (-HISS_UNDER_DB / 10)
    ex = []
    for b in mc:
        td = 10 * np.log10(tc[b] + 1e-30)
        lost = tc[b] < 10 ** (HISS_CLEAR_DB / 10) * floor[b]
        dd, clear = [], []
        for p, l, (a, c) in zip(tc[b], lost, grid[b]):
            mid = 0.5 * (a + c)
            if not l:
                dd.append(10 * np.log10(p - floor[b] + 1e-30))
                if a >= ATTACK_S:
                    clear.append((mid, dd[-1]))
                continue
            ref = 10 * np.log10(under * floor[b] + 1e-30)
            if len(clear) >= 2 and clear[-1][1] < clear[-2][1]:
                (t1, d1), (t2, d2) = clear[-2], clear[-1]
                fall = max((d2 - d1) / max(t2 - t1, 1e-6), -HISS_FALL_DB_S)
                ref = min(ref, max(d2 + fall * (mid - t2), ref + HISS_UNDER_DB - HISS_DEEP_DB))
            dd.append(ref)
        d = 10 * np.log10(mc[b] + 1e-30) - np.array(dd)
        miss = np.where(lost, np.maximum(d, 0.0), np.abs(d))
        on = td >= td.max() - CELL_SPAN_DB
        ex += list(np.maximum(miss - CELL_TOL_DB, 0.0)[on])
    return float(np.sqrt(np.mean(np.square(ex)))) if ex else 0.0


def predicted_against(solved, after, take):
    """How far a solved layer's render stands from what the solve predicted, over the cells the take
    sounds in: median and 90th percentile of the difference, dB."""
    sv, x = solved
    _, cells, _ = sv.evaluate(x, grad=False)
    rate = after.rate
    end = sv.parts.n / rate
    ac, _ = cell_powers(model_of(after, take), rate, end)
    tc, _ = cell_powers(take, rate, end)
    err = []
    for b, d in cells.items():
        actual = 10 * np.log10(ac[b] + 1e-30) - 10 * np.log10(tc[b] + 1e-30)
        on = sv.take[b] >= sv.take[b].max() - CELL_SPAN_DB
        err += list((actual - d)[on])
    err = np.abs(np.array(err))
    return f"{np.median(err):.1f} dB median, {np.percentile(err, 90):.1f} dB at the 90th percentile" if len(err) else "-"


def solve(args):
    """`solve`: the build's levels fitted to its takes on its stems, as `drum_hand.py` edits; the
    build patched with them into `--out` and rendered once to confirm, each layer's misses against
    its take as built, solved, and between two takes."""
    import drum_hand as h
    g.lower_priority()
    rows = manifest_rows(args.manifest)
    build = Path(args.build)
    stems = Path(args.stems or build / "_stems")
    layers = render(args.fit, args.manifest, args.drum, build, stems)
    named = read_named(build / args.drum / "fit-named.tsv")
    metal_rows = h.read_rows(build / args.drum / "metal.tsv")
    toned = {int(r[1]) for r in metal_rows if r[0] == "softer_tone"}
    edits, hard_tables, solved, solves = [], {}, [], {}
    for layer in sorted(layers, key=lambda l: -l.slot):
        takes = takes_of(rows, layer, args.drum, layer.rate)
        if not takes:
            continue
        sv = Solve(layer, takes, named)
        x = sv.run()
        solves[layer.slot] = (sv, x)
        solved.append({"layer": layer.layer, "slot": layer.slot,
                       "levers": [[str(v) for v in lv] for lv in sv.levers], "x": [round(float(v), 3) for v in x]})
        if layer.slot == 2:
            hard_tables = {(lv[1], lv[2]): round(float(v), 2) for lv, v in zip(sv.levers, x)
                           if lv[0] == "table" and abs(v) >= 0.3}
            edits += sv.edits(x, named)
        else:
            mine = sv.edits(x, named, hard_tables)
            have = {(lv[1], lv[2]) for lv in sv.levers if lv[0] == "table"}
            mine += [f"sline:{layer.slot}:{n - 1}:{k - 1}={-v:.2f}" for (n, k), v in hard_tables.items()
                     if (n, k) not in have]
            if hard_tables and layer.slot not in toned:
                print(f"  layer {layer.layer}: no tone of its own, so the hardest's table changes reach it")
                mine = [e for e in mine if not e.startswith("sline:")]
            edits += mine
    dst = h.copy_build(build, args.out)
    for stale in ("_stems",):
        if (dst / stale).exists():
            import shutil
            shutil.rmtree(dst / stale)
    named_p, metal_p = dst / args.drum / "fit-named.tsv", dst / args.drum / "metal.tsv"
    nr, mr = h.read_rows(named_p), h.read_rows(metal_p)
    for e in edits:
        h.edit(nr, mr, e)
    h.write_rows(named_p, nr)
    h.write_rows(metal_p, mr)
    (dst / "edits.txt").write_text("\n".join(edits) + "\n", encoding="utf-8")
    (dst / "solve.json").write_text(json.dumps(solved), encoding="utf-8")
    print(f"{len(edits)} edits -> {dst / 'edits.txt'}")
    after = {l.slot: l for l in render(args.fit, args.manifest, args.drum, dst, dst / "_stems", parts=False)}
    firsts = [t[0] for t in (takes_of(rows, l, args.drum, l.rate) for l in layers) if t]
    noise = drum_noise(firsts, layers[0].rate) if layers else {}
    for layer in sorted(layers, key=lambda l: l.slot):
        takes = takes_of(rows, layer, args.drum, layer.rate)
        if not takes or layer.slot not in after:
            continue
        o, rate = takes[0], layer.rate
        two = misses(takes[1], o, rate, hiss=False) if len(takes) > 1 else 0.0
        print(f"  layer {layer.layer}: misses {misses(model_of(layer, o), o, rate, noise=noise):.1f} dB as built, "
              f"{misses(model_of(after[layer.slot], o), o, rate, noise=noise):.1f} dB solved (two takes {two:.1f}); "
              f"the render against the solve's prediction: {predicted_against(solves[layer.slot], after[layer.slot], o)}")
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("notes")
    p.add_argument("manifest")
    p.add_argument("--checks", default=str(HERE / "drum_notes.tsv"))
    p.add_argument("--only")
    p.add_argument("--build", type=Path)
    p.add_argument("--fit", type=Path, default=g.FIT)
    p.add_argument("--work", type=Path, default=g.REPO / "target" / "cells")
    p.add_argument("--hand", type=Path, default=g.REPO / "target" / "hand")
    p.add_argument("--approved", type=Path, default=g.REPO / "target" / "approved")
    p = sub.add_parser("solve")
    p.add_argument("manifest")
    p.add_argument("build", type=Path)
    p.add_argument("drum")
    p.add_argument("--out", required=True, type=Path)
    p.add_argument("--stems")
    p.add_argument("--fit", type=Path, default=g.FIT)
    args = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    return solve(args) if args.cmd == "solve" else notes(args)


if __name__ == "__main__":
    sys.exit(main())
