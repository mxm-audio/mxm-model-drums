"""Hand-tuning a drum against its recording: variants of a build's patch, and the readings that show
what a change did, model against take, each layer. The method and what it found:
`docs/hand-tuning-a-drum.md`.

    python drum_hand.py <command> ...

Variants (each a copy of a build, <from> to <to>, `_render` left behind):
    patch   <from> <to> <drum> <edit>...        named edits to fit-named.tsv and metal.tsv (below)
    stretch <from> <to> <drum> [--bands 9-13] [--stretch 2] [--peak 0] [--tick-db DB]
                                                bands' curve points stretched in time, the curve kept
                                                from its 7 ms point on, the new second point a click
Each takes --why "<reason>" and writes how it was made, its parent, edits and reason, to
<to>/version.txt, and the same as an entry in its drum's log, where what the version read and whether
it was kept go after it (the owner, 2026-10-23). A drum's versions live in its own folder,
target/hand/<drum>/v1, v2, ... (`patch <drum>/v9 <drum>/v10 <drum>`), its log there as log.md; a
version made anywhere else logs to <drum>.md beside it.

Readings (each renders <build> through the fit's `page` into <build>/_render first, at low
priority, unless it is there; `--render` renders again):
    bands   <drum> <build> [--quiet]            each metal band, model minus take per window, from a
                                                Hann spectrum ("." where the window cannot part the
                                                band); the hiss, strike highs and body gain lines
    waves   <drum> <build> [--ms 80] [--cut 200] the waveforms overlaid, whole and under <cut> Hz:
                                                <build>/_render/waves-<ms>.png
    halves  <drum> <build> [--cut 150]          the low end's half cycles (start, rate, peak) and its
                                                low spectrum's peaks in four windows
    mode    <drum> <build> --hz 31 [--width 6]  one low mode's envelope, band-passed, against the
                                                take's peak, 20 ms to 2 s
    click   <drum> <build>                      the energy above 2 kHz per 0.5 ms over 12 ms
    tail    <drum> <build> [--layer 1]          each band late in the ring, model and take, against the
                                                take's noise floor: a ring that is the recording's noise
    rest    <drum> <build>... [--layer 3]       the listener's rest pitch and strongest mode
                                                (160-400 ms), as the gate reads them
    rattle  <drum> <build>                      a sizzle cymbal's rattle: the top's kicks a second,
                                                their rise and its scatter (`drum_gate.rattle`)

Every reading matches the model to the take in body loudness (`drum_gate.body`) after cutting both
at their onsets (`drum_gate.onset`), as the gate does.

Common: --fit EXE (default $MXM_DRUMS_FIT, else this repository's release
`model_drums_kick_synth_fit`); --manifest TSV (default $MXM_DRUMS_MANIFEST): the fit's local manifest,
never committed, which names research-only recordings.

Edits (`patch`); slot 0 is the softest reading, 1 the middle, 2 the hardest:
    set:NAME=VALUE        a named setting in fit-named.tsv (the fit clamps each to its range)
    add:NAME=DB           add to a named setting
    tick:SLOT=DB          scale a reading's tick
    stable:SLOT:N=DB      add to a softer reading's table N level (slot 0 or 1; N from 0)
    sdecay:SLOT:N=X       a softer reading's table N decay, as a multiple of the table's T60s
    sline:SLOT:N:K=DB     add to a softer reading's line K of table N
    band:SLOT:B:K=DB      add to band B's curve at point K
    silence:SLOT:B:K      band B's curve at point K silent
    late:SLOT:B=RATE      band B's ring past 500 ms: its 1.5, 4 and 8 s points fall RATE dB/s from its
                          500 ms point (a louder point kept), where a build's curves fall silent
    exact:SLOT:K=DB       add to exact line K's level (each reading has its own lines); a band's table
                          is scaled to unit power, so a level moves the band's other lines the other way
    trim:SLOT:K=DB        add to exact line K's trim: that line alone, the band's scale kept
    exactmove:SLOT:K=HZ   move exact line K to HZ, its level and trim kept
    metalgain:DB          the whole metal (every band, reading and tick) against the tables
    rattle:SLOT=R,J,T     a sizzle cymbal's rattle (`Rattle`): R kicks a second, each lifting the top
                          bands J dB, falling back over T s; R 0 takes it out
    nometal               the metal silent: the tables alone

Local only: the renders hold the recordings, third-party and research-only.
"""

import argparse
import datetime
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import butter, find_peaks, hilbert, sosfiltfilt

sys.path.insert(0, str(Path(__file__).resolve().parent))
import drum_gate as g  # noqa: E402

KNOT_MS = [0, 2, 7, 20, 60, 170, 500, 1500, 4000, 8000]
SILENT = -200.0
WINDOWS_MS = [(0, 10), (10, 20), (20, 40), (40, 80), (80, 160), (160, 320), (320, 640), (640, 1280)]


# --- The patch ---------------------------------------------------------------------------------

def copy_build(src, dst):
    src, dst = Path(src), Path(dst)
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(src, dst, ignore=shutil.ignore_patterns("_render"))
    return dst


def record(src, dst, drum, edits, why):
    """How a version was made, in it (`version.txt`: one `key<TAB>value` a line, an `edit` line each)
    and as an entry in its drum's log (`log.md` in the drum's folder, `<drum>.md` beside a version
    made elsewhere), so every version names its parent and every step tried on a drum is in one place
    (the owner, 2026-10-23)."""
    try:
        parent = os.path.relpath(src, dst.parent)
    except ValueError:  # another drive
        parent = str(Path(src).resolve())
    when = datetime.datetime.now().strftime("%Y-%m-%d %H:%M")
    rows = [("from", parent), ("drum", drum), ("made", when), ("why", why or "")] + [("edit", e) for e in edits]
    (dst / "version.txt").write_text("".join(f"{k}\t{v}\n" for k, v in rows), encoding="utf-8", newline="\n")
    log = dst.parent / ("log.md" if dst.parent.name == drum else f"{drum}.md")
    head = "" if log.exists() else (
        f"# {drum}\n\nEach version as `drum_hand.py` made it, then what it read and whether it was kept; "
        "tries on a render that made no version between them.\n")
    entry = (f"\n## {dst.name}, from {parent} ({when})\n\n" + (f"{why}\n\n" if why else "")
             + "".join(f"- `{e}`\n" for e in edits or ["(no edits)"]))
    with log.open("a", encoding="utf-8", newline="\n") as f:
        f.write(head + entry)


def read_rows(path):
    return [line.split("\t") for line in path.read_text(encoding="utf-8").splitlines()]


def write_rows(path, rows):
    path.write_text("\n".join("\t".join(r) for r in rows) + "\n", encoding="utf-8", newline="\n")


def edit(named, metal, e):
    kind, _, rest = e.partition(":")
    if kind in ("set", "add"):
        name, val = rest.split("=")
        r = next(r for r in named if r[0] == name)
        r[1] = str(float(val) if kind == "set" else float(r[1]) + float(val))
    elif kind == "tick":
        slot, db = rest.split("=")
        f = 10 ** (float(db) / 20)
        if slot == "2":
            r = next(r for r in metal if r[0] == "strike")
            r[1] = str(float(r[1]) * f)
        else:
            r = next(r for r in metal if r[0] == "softer" and r[1] == slot)
            r[3] = str(float(r[3]) * f)
    elif kind in ("stable", "sdecay"):
        key, val = rest.split("=")
        slot, n = key.split(":")
        r = next(r for r in metal if r[0] == "softer_table" and r[1] == slot and r[2] == n)
        if kind == "stable":
            r[3] = str(float(r[3]) + float(val))
        else:
            r[4] = str(float(val))
    elif kind == "sline":
        key, db = rest.split("=")
        slot, n, k = key.split(":")
        r = next((r for r in metal if r[0] == "softer_line" and r[1:4] == [slot, n, k]), None)
        if r is None:
            r = ["softer_line", slot, n, k, "0"]
            metal.append(r)
        r[4] = str(float(r[4]) + float(db))
    elif kind in ("band", "silence"):
        key, _, db = rest.partition("=")
        slot, b, k = key.split(":")
        if slot == "2":
            r = next(r for r in metal if r[0] == "band" and r[1] == b)
            i = 6 + int(k)
        else:
            r = next(r for r in metal if r[0] == "softer_band" and r[1] == slot and r[2] == b)
            i = 3 + int(k)
        r[i] = str(SILENT) if kind == "silence" else str(float(r[i]) + float(db))
    elif kind == "late":
        key, _, rate = rest.partition("=")
        slot, b = key.split(":")
        if slot == "2":
            r = next(r for r in metal if r[0] == "band" and r[1] == b)
            i = 6
        else:
            r = next(r for r in metal if r[0] == "softer_band" and r[1] == slot and r[2] == b)
            i = 3
        at = float(r[i + 6])
        if at > SILENT + 1:
            for k in (7, 8, 9):
                want = at - float(rate) * (KNOT_MS[k] - KNOT_MS[6]) / 1000.0
                r[i + k] = str(max(float(r[i + k]), want))
    elif kind in ("exact", "exactmove", "trim"):
        key, _, val = rest.partition("=")
        slot, k = key.split(":")
        if slot == "2":
            r = next(r for r in metal if r[0] == "exact" and r[1] == k)
            hz = 2
        else:
            r = next(r for r in metal if r[0] == "softer_exact" and r[1] == slot and r[2] == k)
            hz = 3
        if kind == "exact":
            r[hz + 1] = str(float(r[hz + 1]) + float(val))
        elif kind == "trim":
            r[hz + 2] = str(float(r[hz + 2]) + float(val))
        else:
            r[hz] = val
    elif kind == "metalgain":
        db = float(rest)
        for r in metal:
            if r[0] in ("band", "softer_band"):
                i = 6 if r[0] == "band" else 3
                r[i:i + 10] = [v if float(v) <= SILENT else str(float(v) + db) for v in r[i:i + 10]]
            elif r[0] == "strike":
                r[1] = str(float(r[1]) * 10 ** (db / 20))
            elif r[0] == "softer":
                r[3] = str(float(r[3]) * 10 ** (db / 20))
    elif kind == "rattle":
        slot, _, val = rest.partition("=")
        rate, jump, relax = val.split(",")
        metal[:] = [r for r in metal if not (r[0] == "rattle" and r[1] == slot)]
        if float(rate) > 0:
            metal.append(["rattle", slot, rate, jump, relax])
    elif kind == "nometal":
        for r in metal:
            if r[0] == "band":
                r[6:16] = [str(SILENT)] * 10
            elif r[0] == "softer_band":
                r[3:13] = [str(SILENT)] * 10
            elif r[0] == "strike":
                r[1] = "0"
            elif r[0] == "softer":
                r[3] = "0"
    else:
        raise SystemExit(f"unknown edit {e}")


def cmd_patch(a):
    dst = copy_build(a.src, a.dst)
    named_p, metal_p = dst / a.drum / "fit-named.tsv", dst / a.drum / "metal.tsv"
    named, metal = read_rows(named_p), read_rows(metal_p)
    for e in a.edits:
        edit(named, metal, e)
    write_rows(named_p, named)
    write_rows(metal_p, metal)
    record(a.src, dst, a.drum, a.edits, a.why)
    print("wrote", dst)


def curve_at(curve, ms):
    """The curve at `ms`, straight in dB between its points (the voice's law); past the last point,
    on along the last two's slope."""
    c = np.array(curve, dtype=float)
    t = np.array(KNOT_MS, dtype=float)
    if ms >= t[-1]:
        return c[-1] + (c[-1] - c[-2]) * (ms - t[-1]) / (t[-1] - t[-2])
    return float(np.interp(ms, t, c))


def cmd_stretch(a):
    """A band's points sit at `KNOT_MS` times its stretch; stretched, each point takes the old
    curve's value at its new time, so the curve holds from 7 ms on, and the second point, now at
    2·stretch ms, is set to the louder of the old 2 and 7 ms points plus `peak`."""
    lo, hi = (int(v) for v in a.bands.split("-"))
    dst = copy_build(a.src, a.dst)
    path = dst / a.drum / "metal.tsv"
    rows = read_rows(path)

    def remap(curve):
        new = [curve_at(curve, a.stretch * ms) for ms in KNOT_MS]
        new[0] = curve[0]
        new[1] = max(curve[1], curve[2]) + a.peak
        return [SILENT if v <= SILENT else v for v in new]

    for r in rows:
        if r[0] == "band" and lo <= int(r[1]) <= hi:
            r[5] = str(a.stretch)
            r[6:16] = [str(v) for v in remap([float(v) for v in r[6:16]])]
        elif r[0] == "softer_band" and lo <= int(r[2]) <= hi:
            r[3:13] = [str(v) for v in remap([float(v) for v in r[3:13]])]
        elif a.tick_db is not None and r[0] == "strike":
            r[1] = str(float(r[1]) * 10 ** (a.tick_db / 20))
        elif a.tick_db is not None and r[0] == "softer":
            r[3] = str(float(r[3]) * 10 ** (a.tick_db / 20))
    write_rows(path, rows)
    record(a.src, dst, a.drum, [f"stretch --bands {a.bands} --stretch {a.stretch} --peak {a.peak}"
                                + ("" if a.tick_db is None else f" --tick-db {a.tick_db}")], a.why)
    print("wrote", dst)


# --- Renders -----------------------------------------------------------------------------------

def fit_exe(a):
    return Path(a.fit or os.environ.get("MXM_DRUMS_FIT") or g.FIT)


def manifest(a):
    m = a.manifest or os.environ.get("MXM_DRUMS_MANIFEST")
    if not m:
        raise SystemExit("no manifest: pass --manifest or set MXM_DRUMS_MANIFEST")
    return Path(m)


def render(a, build, force=False):
    """The build's layers rendered beside their first takes, as the gate's page renders them; the
    site and its mapping."""
    site = Path(build) / "_render"
    if force or not (site / "ab-mapping.json").exists():
        subprocess.run([str(fit_exe(a)), str(manifest(a)), "page", "--drum", a.drum, "--rung", "14",
                        "--from", str(build), "--site", str(site)], check=True, capture_output=True,
                       creationflags=getattr(subprocess, "BELOW_NORMAL_PRIORITY_CLASS", 0))
    return site, json.loads((site / "ab-mapping.json").read_text(encoding="utf-8"))


def hits(a, build, force=False):
    """Each layer's model and take from their onsets, the model matched to the take in body
    loudness: (layer, model, take, rate, model's gain in dB, the model's mapping row)."""
    site, mapping = render(a, build, force)
    for e in mapping:
        rate, whole = wavfile.read(site / "audio" / f"{e['id']:03d}-model.wav")
        whole = whole.astype(float)
        _, o = wavfile.read(site / "audio" / f"{e['id']:03d}-original.wav")
        o = g.from_onset(o.astype(float))
        m = whole[g.onset(whole):]
        gain = g.body(o, rate) / g.body(m, rate)
        layer = re.search(r"layer (\d+)", e["label"]).group(1)
        yield layer, m * gain, o, rate, 20 * np.log10(gain), e


def lowpass(x, rate, hz):
    return sosfiltfilt(butter(4, hz, fs=rate, output="sos"), x)


# --- Readings ----------------------------------------------------------------------------------

def cmd_bands(a):
    metal = read_rows(Path(a.build) / a.drum / "metal.tsv")
    lo = float(next(r for r in metal if r[0] == "lo_hz")[1])
    hi = float(next(r for r in metal if r[0] == "hi_hz")[1])
    edges = [lo * (hi / lo) ** (b / 14) for b in range(15)]
    for layer, m, o, rate, gain, _ in hits(a, a.build, a.render):
        hiss = g.hiss(m, o, rate)
        print(f"== {a.drum} layer {layer}: hiss {hiss if hiss is None else round(hiss, 1)} dB; strike highs "
              f"{g.strike_highs(m, o, rate):+.1f} dB; body gain {-gain:+.1f} dB")
        if a.quiet:
            continue
        print("   model minus take per band, ms: " + " ".join(f"{p}-{q}" for p, q in WINDOWS_MS)
              + "  | take, against its loudest")
        for b_lo, b_hi in zip(edges, edges[1:]):
            cells = []
            for p, q in WINDOWS_MS:
                if b_hi - b_lo < 2 / ((q - p) / 1000):
                    cells.append(None)
                    continue

                def power(x):
                    seg = x[int(p / 1000 * rate):int(q / 1000 * rate)]
                    n = 1 << max(14, int(np.ceil(np.log2(8 * len(seg)))))
                    s = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), n)) ** 2
                    f = np.fft.rfftfreq(n, 1 / rate)
                    return s[(f >= b_lo) & (f < b_hi)].sum() + 1e-30

                pm, po = power(m), power(o)
                cells.append((10 * np.log10(pm / po), 10 * np.log10(po)))
            top = max(c[1] for c in cells if c)
            print(f"   {b_lo:6.0f}-{b_hi:6.0f} " + " ".join("     ." if c is None else f"{c[0]:+6.1f}" for c in cells)
                  + "  | " + " ".join("   ." if c is None else f"{c[1] - top:4.0f}" for c in cells))


def cmd_waves(a):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    rows = list(hits(a, a.build, a.render))
    fig, axes = plt.subplots(len(rows), 2, figsize=(16, 3.2 * len(rows)), squeeze=False)
    for row, (layer, m, o, rate, _, _) in zip(axes, rows):
        n = int(a.ms / 1000 * rate)
        t = np.arange(n) / rate * 1000
        for ax, (mm, oo, what) in zip(row, [(m, o, "whole"),
                                             (lowpass(m, rate, a.cut), lowpass(o, rate, a.cut), f"under {a.cut:.0f} Hz")]):
            ax.plot(t, oo[:n], color="black", lw=1.2, label="take")
            ax.plot(t, mm[:n], color="tab:red", lw=0.9, alpha=0.85, label="model")
            ax.set_title(f"{Path(a.build).name} layer {layer}, {what}")
            ax.axhline(0, color="grey", lw=0.5)
            ax.grid(alpha=0.3)
            ax.legend(loc="upper right")
        row[1].set_xlabel("ms after the onset")
    fig.tight_layout()
    out = Path(a.build) / "_render" / f"waves-{a.ms:.0f}.png"
    fig.savefig(out, dpi=80)
    print(out)


def cmd_halves(a):
    def halves(x, rate, until=0.15):
        z = np.where(np.diff(np.sign(x[:int(until * rate)])) != 0)[0]
        top = np.abs(x[:int(until * rate)]).max()
        out = []
        for p, q in zip(z, z[1:]):
            if q - p < 0.0015 * rate:
                continue
            k = p + np.argmax(np.abs(x[p:q]))
            out.append(f"{1000 * p / rate:.1f}:{rate / (2 * (q - p)):.0f}Hz{20 * np.log10(abs(x[k]) / top):+.0f}")
        return out

    def peaks(x, rate, p, q):
        seg = x[int(p * rate):int(q * rate)]
        s = 10 * np.log10(np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 17)) ** 2 + 1e-30)
        f = np.fft.rfftfreq(1 << 17, 1 / rate)
        k = (f > 20) & (f < 300)
        pk, _ = find_peaks(s[k], prominence=4)
        pk = sorted(pk, key=lambda i: -s[k][i])[:5]
        top = s[k].max()
        return ", ".join(f"{f[k][i]:.0f}{s[k][i] - top:+.0f}" for i in sorted(pk))

    for layer, m, o, rate, _, _ in hits(a, a.build, a.render):
        print(f"== layer {layer}")
        for name, x in (("take ", o), ("model", m)):
            print(f"   {name} half cycles (start ms: Hz, peak dB): " + "  ".join(halves(lowpass(x, rate, a.cut), rate)))
        for p, q in ((0.02, 0.06), (0.06, 0.16), (0.16, 0.4), (0.4, 1.0)):
            print(f"   {1000 * p:.0f}-{1000 * q:.0f} ms peaks (Hz, dB): take {peaks(o, rate, p, q)} | model {peaks(m, rate, p, q)}")


def cmd_mode(a):
    times = [20, 40, 60, 100, 150, 200, 300, 450, 700, 1000, 1500, 2000]
    for layer, m, o, rate, _, _ in hits(a, a.build, a.render):
        sos = butter(2, [a.hz - a.width, a.hz + a.width], btype="band", fs=rate, output="sos")
        em, eo = (np.abs(hilbert(sosfiltfilt(sos, x))) for x in (m, o))
        top = eo.max()

        def at(x, ms):
            i, w = int(ms / 1000 * rate), int(0.01 * rate)
            return 20 * np.log10(x[max(0, i - w):i + w].mean() / top + 1e-12) if i < len(x) else float("nan")

        print(f"layer {layer} ms:  " + " ".join(f"{t:6d}" for t in times))
        print("   take    " + " ".join(f"{at(eo, t):6.1f}" for t in times))
        print("   model   " + " ".join(f"{at(em, t):6.1f}" for t in times))


def cmd_click(a):
    for layer, m, o, rate, _, _ in hits(a, a.build, a.render):
        sos = butter(4, 2000, btype="high", fs=rate, output="sos")

        def steps(x):
            h = sosfiltfilt(sos, x[:int(0.03 * rate)])
            w = int(0.0005 * rate)
            return np.array([np.mean(h[i:i + w] ** 2) for i in range(0, int(0.012 * rate), w)])

        sm, so = steps(m), steps(o)
        top = so.max()
        print(f"layer {layer} ms:  " + " ".join(f"{0.5 * i:4.1f}" for i in range(len(so))))
        print("   take   " + " ".join(f"{10 * np.log10(v / top):+4.0f}" for v in so))
        print("   model  " + " ".join(f"{10 * np.log10(v / top):+4.0f}" for v in sm))


def cmd_tail(a):
    """Each metal band late in the ring: the model's level and the take's in windows from 0.3 s to
    the end, against the take's floor there (its quietest quarter-second in its last second, the
    recording's noise). A model that stays up where its take has come down to that floor is playing
    the noise as a ring."""
    metal = read_rows(Path(a.build) / a.drum / "metal.tsv")
    lo = float(next(r for r in metal if r[0] == "lo_hz")[1])
    hi = float(next(r for r in metal if r[0] == "hi_hz")[1])
    edges = [lo * (hi / lo) ** (b / 14) for b in range(15)]
    for layer, m, o, rate, _, _ in hits(a, a.build, a.render):
        if a.layer and layer != a.layer:
            continue
        end = min(len(m), len(o)) / rate
        spans = [(0.3, 0.6), (0.6, 1.2), (1.2, 2.4), (2.4, end)]
        spans = [(p, q) for p, q in spans if q - p > 0.1 and q <= end]

        def level(x, p, q, b_lo, b_hi):
            seg = x[int(p * rate):int(q * rate)]
            s = np.abs(np.fft.rfft(seg * np.hanning(len(seg)))) ** 2
            f = np.fft.rfftfreq(len(seg), 1 / rate)
            return 10 * np.log10(s[(f >= b_lo) & (f < b_hi)].mean() + 1e-30)

        print(f"== {a.drum} layer {layer}, {end:.1f} s: model / take dB per window, against the take's floor "
              "(its quietest 0.25 s in its last second)")
        print("   band Hz       " + "  ".join(f"{p:.1f}-{q:.1f} s" for p, q in spans))
        for b_lo, b_hi in zip(edges, edges[1:]):
            floor = min(level(o, t, t + 0.25, b_lo, b_hi) for t in np.arange(max(0.3, end - 1.0), end - 0.25, 0.05))
            cells = [f"{level(m, p, q, b_lo, b_hi) - floor:+5.0f}/{level(o, p, q, b_lo, b_hi) - floor:+4.0f}"
                     for p, q in spans]
            print(f"   {b_lo:5.0f}-{b_hi:5.0f}  " + "  ".join(f"{c:>11}" for c in cells))


def cmd_rattle(a):
    """A sizzle cymbal's rattle, model and take, each layer (`drum_gate.rattle`): its kicks a second,
    their median rise, the top's scatter about its running median and its wander about its decay."""
    for layer, m, o, rate, _, _ in hits(a, a.build, a.render):
        rm, ro = g.rattle(m, rate), g.rattle(o, rate)
        if rm is None or ro is None:
            print(f"== {a.drum} layer {layer}: too short to read")
            continue
        print(f"== {a.drum} layer {layer}: kicks {rm[0]:.1f} / {ro[0]:.1f} a second, rise {rm[1]:.1f} / "
              f"{ro[1]:.1f} dB, scatter {rm[2]:.1f} / {ro[2]:.1f} dB, wander {rm[3]:.1f} / {ro[3]:.1f} dB "
              "(model / take)")


def cmd_rest(a):
    import tempfile
    for build in a.builds:
        for layer, m, o, rate, _, _ in hits(a, build, a.render):
            if layer != a.layer:
                continue
            d = Path(tempfile.mkdtemp())
            wavfile.write(d / "ref.wav", rate, o.astype(np.float32))
            wavfile.write(d / "cand.wav", rate, m.astype(np.float32))
            subprocess.run([str(g.LISTEN), "compare", str(d / "ref.wav"), str(d / "cand.wav"), "--family",
                            "percussive", "--md", str(d / "r.md"), "--quiet"], capture_output=True)
            t = (d / "r.md").read_text(encoding="utf-8")
            shutil.rmtree(d, ignore_errors=True)
            rest = re.search(r"Rest pitch, 160–400 ms: ([\d.]+) → ([\d.]+) Hz", t)
            strong = re.search(r"Strongest mode, 160–400 ms: ([\d.]+) → ([\d.]+) Hz", t)
            why = re.search(r"the rule takes the lowest[^\n]*", t)
            print(f"{build} layer {layer}: rest {'the same' if not rest else ' → '.join(rest.groups())} Hz, "
                  f"strongest mode {'the same' if not strong else ' → '.join(strong.groups())} Hz"
                  + (f"\n   {why.group(0)}" if why else ""))


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--fit")
    ap.add_argument("--manifest")
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("patch")
    p.add_argument("src"), p.add_argument("dst"), p.add_argument("drum"), p.add_argument("edits", nargs="*")
    p.add_argument("--why", default="")
    p = sub.add_parser("stretch")
    p.add_argument("src"), p.add_argument("dst"), p.add_argument("drum")
    p.add_argument("--why", default="")
    p.add_argument("--bands", default="9-13")
    p.add_argument("--stretch", type=float, default=2.0)
    p.add_argument("--peak", type=float, default=0.0)
    p.add_argument("--tick-db", type=float, default=None)
    for name in ("bands", "waves", "halves", "mode", "click", "tail", "rattle"):
        p = sub.add_parser(name)
        p.add_argument("drum"), p.add_argument("build")
        p.add_argument("--render", action="store_true")
        if name == "bands":
            p.add_argument("--quiet", action="store_true")
        if name == "waves":
            p.add_argument("--ms", type=float, default=80)
            p.add_argument("--cut", type=float, default=200)
        if name == "halves":
            p.add_argument("--cut", type=float, default=150)
        if name == "mode":
            p.add_argument("--hz", type=float, required=True)
            p.add_argument("--width", type=float, default=6)
        if name == "tail":
            p.add_argument("--layer", default=None)
    p = sub.add_parser("rest")
    p.add_argument("drum"), p.add_argument("builds", nargs="+")
    p.add_argument("--layer", default="3")
    p.add_argument("--render", action="store_true")
    a = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    g.lower_priority()
    {"patch": cmd_patch, "stretch": cmd_stretch, "bands": cmd_bands, "waves": cmd_waves, "halves": cmd_halves,
     "mode": cmd_mode, "click": cmd_click, "tail": cmd_tail, "rattle": cmd_rattle, "rest": cmd_rest}[a.cmd](a)


if __name__ == "__main__":
    main()
