"""A screen for models obviously unlike their takes, before the owner hears them (the owner,
2026-10-22: "Some of the sounds you make me evaluate/compare are very obviously different from the
originals ... Some simple way to catch obvious bad ones?").

Model and take, cut at their onsets and matched in body loudness as the gate matches them, are read
on a fine grid: every 5 ms, in third-octave bands from 40 Hz to 16 kHz, each band's window long
enough for its lowest frequency (5 ms up high, up to 80 ms at the bottom), its energy averaged over
20 ms. A cell is heard where either sound stands within 60 dB of the take's loudest cell. The
difference, model minus take in dB, is read against the same difference between two takes of the
same strength (the gate's `NNN-take-cand` and `NNN-take-ref`): what a second hit of the real drum
differs by is no fault.

Two numbers a hit, weighted by loudness: the share of heard cells more than 10 dB off, and the
largest connected patch of them (cells off the same way, in time and frequency), by its share of
the loudness. A hit is **obviously off** where over 15 % of it is off and well over the takes'
own, or one patch carries over 15 % of its loudness: no hit the owner approved reaches either.

    python drum_screen.py <site or gate dir> [--only drum,drum] [--ids 154,155]

A site is read through its `gate/<drum>/NNN-{model,take}-{cand,ref}.wav` (NNN the drum's hit, soft,
middle, hard); `--ids` keeps the page rows asked for. Local only: the audio holds the recordings.
"""

import argparse
import json
import math
import sys
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.ndimage import label, uniform_filter1d
from scipy.signal import stft

sys.path.insert(0, str(Path(__file__).resolve().parent))
import drum_gate as g  # noqa: E402

HOP_S = 0.005
SMOOTH_FRAMES = 4
BANDS = [40.0 * 2 ** (k / 3) for k in range(27)]  # 40 Hz .. 16 kHz, third octaves
WINDOWS_S = (0.005, 0.010, 0.020, 0.040, 0.080)
RANGE_DB = 60.0
OFF_DB = 10.0
SHARE_OFF = 0.15
PATCH_WEIGHT = 0.15
ABOVE_FLOOR_DB = 10.0  # the take's recording hiss is no drum: missing counts only this far over it


def mono(path):
    rate, raw = wavfile.read(path)
    x = raw.astype(np.float64)
    if np.issubdtype(raw.dtype, np.integer):
        x /= float(np.iinfo(raw.dtype).max)
    if x.ndim > 1:
        x = x.mean(axis=1)
    return rate, x


def window_for(f_lo):
    want = 4.0 / f_lo
    return next((w for w in WINDOWS_S if w >= want), WINDOWS_S[-1])


def cells(x, rate, frames):
    """Each band's energy every 5 ms (dB), its window as long as its lowest frequency asks."""
    hop = int(round(HOP_S * rate))
    out = np.full((len(BANDS), frames), -300.0)
    for w in WINDOWS_S:
        bands = [b for b, f in enumerate(BANDS) if window_for(f / 2 ** (1 / 6)) == w]
        if not bands:
            continue
        n = int(round(w * rate))
        pad = np.concatenate([np.zeros(n // 2), x, np.zeros(n)])
        f, _, z = stft(pad, rate, window="hann", nperseg=n, noverlap=n - hop, nfft=max(n, 1 << 12),
                       boundary=None, padded=True)
        p = np.abs(z) ** 2
        for b in bands:
            lo, hi = BANDS[b] / 2 ** (1 / 6), BANDS[b] * 2 ** (1 / 6)
            sel = (f >= lo) & (f < hi)
            e = p[sel].sum(axis=0)[:frames] if sel.any() else np.zeros(frames)
            # a running mean's rounding dips a hair under zero, and a NaN cell passes every test
            e = np.maximum(uniform_filter1d(np.pad(e, (0, max(0, frames - len(e)))), SMOOTH_FRAMES), 0.0)
            out[b] = 10 * np.log10(e + 1e-30)
    return out


def sounding_s(x, rate):
    """Until the sound falls 60 dB under its peak, in 5 ms steps."""
    hop = int(round(HOP_S * rate))
    env = np.array([np.sqrt(np.mean(x[i:i + hop] ** 2) + 1e-30) for i in range(0, max(1, len(x) - hop), hop)])
    above = np.where(env > env.max() * 10 ** (-RANGE_DB / 20))[0]
    return (above[-1] + 1) * HOP_S if len(above) else HOP_S


def compare(cand_path, ref_path):
    """Model (or a second take) against the take: the share of heard cells 10 dB off and the
    largest patch, both weighted by loudness."""
    rate, c = mono(cand_path)
    _, r = mono(ref_path)
    r = g.from_onset(r)
    c = c[g.onset(c):]
    c = c * g.body(r, rate) / max(g.body(c, rate), 1e-30)
    length = min(max(sounding_s(r, rate), sounding_s(c, rate)), 3.0)
    frames = int(length / HOP_S)
    n = int(length * rate) + rate // 10
    c = np.pad(c[:n], (0, max(0, n - len(c))))
    r = np.pad(r[:n], (0, max(0, n - len(r))))
    a, b = cells(c, rate, frames), cells(r, rate, frames)
    top = b.max()
    floor = top - RANGE_DB - 10.0
    a, b = np.maximum(a, floor), np.maximum(b, floor)
    heard = np.maximum(a, b) > top - RANGE_DB
    # Each band's floor in the take, its quietest tenth while it sounds: its hiss. Where the take is
    # near it, the model may be under it (the hiss is cut on purpose), never over it unnoticed.
    hiss = np.percentile(b, 10, axis=1, keepdims=True)
    drum = b > hiss + ABOVE_FLOOR_DB
    d = a - b
    d = np.where(drum | (d > 0), d, 0.0)
    w = 10 ** (np.maximum(a, b) / 20) * heard
    w = w / w.sum() if w.sum() > 0 else w
    off = (np.abs(d) > OFF_DB) & heard
    share = float((w * off).sum())
    patches = []
    for sign in (1, -1):
        lab, k = label((sign * d > OFF_DB) & heard)
        for i in range(1, k + 1):
            m = lab == i
            ms = m.any(axis=0).sum() * HOP_S * 1000
            octs = m.any(axis=1).sum() / 3
            # its size as heard: cells in it, each 5 ms by a third of an octave, by loudness
            area = float(m.sum()) * HOP_S * 1000 / 3
            weight = float((w * m).sum())
            rows = np.where(m.any(axis=1))[0]
            cols = np.where(m.any(axis=0))[0]
            patches.append({"area": area, "weight": weight, "sign": sign, "mean_db": float(d[m].mean()),
                            "ms": (cols[0] * HOP_S * 1000, (cols[-1] + 1) * HOP_S * 1000),
                            "hz": (BANDS[rows[0]] / 2 ** (1 / 6), BANDS[rows[-1]] * 2 ** (1 / 6)),
                            "span_ms": ms, "octaves": octs})
    patches.sort(key=lambda p: -p["area"])
    return {"share": share, "patch": patches[0] if patches else None, "length_s": length}


def verdict(model, takes):
    """Obviously off: much of it 10 dB away where the takes are not, or one patch carrying much of
    its loudness. Set on the owner's verdicts (2026-10-22): no hit he approved is over 13 % off or
    has a patch over 12 % of its loudness; the hits he sent back or never got past, 20-80 %."""
    why = []
    ts = takes["share"] if math.isfinite(takes["share"]) else 0.0
    if model["share"] > SHARE_OFF and model["share"] > 2 * ts + 0.05:
        why.append(f"{model['share'] * 100:.0f}% of it heard 10 dB off (the takes {ts * 100:.0f}%)")
    p = model["patch"]
    if p and p["weight"] > PATCH_WEIGHT:
        how = "too loud" if p["sign"] > 0 else "missing"
        why.append(f"{how} by {abs(p['mean_db']):.0f} dB over {p['ms'][0]:.0f}-{p['ms'][1]:.0f} ms, "
                   f"{p['hz'][0]:.0f}-{p['hz'][1]:.0f} Hz ({p['weight'] * 100:.0f}% of its loudness)")
    return why


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("where", type=Path)
    ap.add_argument("--only", help="these drums, a,b")
    ap.add_argument("--ids", help="these page rows, a,b (a site's gate.json names them)")
    ap.add_argument("--json", type=Path, help="write the readings here")
    a = ap.parse_args()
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
    for d in sorted(p for p in gate_dir.iterdir() if p.is_dir()):
        if only and d.name not in only:
            continue
        for mc in sorted(d.glob("[0-9][0-9][0-9]-model-cand.wav")):
            n = mc.name[:3]
            row = rows.get((d.name, int(n)))
            if ids is not None and row not in ids:
                continue
            tc, tr, mr = d / f"{n}-take-cand.wav", d / f"{n}-take-ref.wav", d / f"{n}-model-ref.wav"
            if not (tc.exists() and tr.exists() and mr.exists()):
                continue
            m, t = compare(mc, mr), compare(tc, tr)
            why = verdict(m, t)
            out.append({"drum": d.name, "hit": n, "row": row, "model": m, "takes": t, "off": why})
            mark = "OFF " if why else "ok  "
            print(f"{mark}{d.name:16s} {n} row {row if row else '-':>4}  off {m['share'] * 100:5.1f}% "
                  f"(takes {t['share'] * 100:5.1f}%)  {'; '.join(why)}", flush=True)
    if a.json:
        a.json.write_text(json.dumps(out, indent=1), encoding="utf-8")


if __name__ == "__main__":
    main()
