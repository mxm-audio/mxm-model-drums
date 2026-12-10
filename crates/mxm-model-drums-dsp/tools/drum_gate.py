"""The gate a drum passes before it reaches the owner's review page: every check of
`docs/modelling-a-cymbal.md`, "Before a page reaches the owner", run for one drum at a time and
judged against how far the drum's own recordings differ from each other.

    python drum_gate.py <manifest.tsv> <drum> <build dir> --label "Tom, 14-inch" --site <site dir>
        [--override "why it goes up anyway"] [--fit EXE] [--listen EXE] [--page-tools DIR]

<manifest.tsv> is the fit's local, never committed manifest; <build dir> a build's output (`build
--out`), holding <drum>/fit-named.tsv. For one drum:

1. Its soft, middle and hard layers rendered from the build, each take's whole ring (the fit's
   `page` mode), beside each layer's first take.
2. Each layer's second take decoded (ffmpeg) and matched to the first in body loudness: the drum
   against itself, the yardstick.
3. Per hit, the model against the first take, and the second take against it, by:
   - the listener (`listen compare`): ringing lines the model lacks, the rest pitch, its top findings;
   - lines the model rings louder than the take, 40-400 Hz at a second's resolution (an extra tone
     at a pitch the take does not ring escapes the first);
   - the strike's click, high-passed at 2 kHz over the first 5 ms (`STRIKE_HZ`, `STRIKE_S`);
   - the octaves over 0.05-1.5 s, the largest miss;
   - the recording's hiss: the model's highs where the take is down to its floor, against that floor
     (`FLOOR_UNDER_DB`; on its own, not against the takes, which carry the same hiss).
4. The verdict per hit (`MARGINS`): a measure past the takes' own by its margin fails; the rest
   pitch counts only where the two takes agree on one, and where the listener reads the model's off
   the take's, only by the two lines themselves (`rest_lines`): the take's line missing from the
   model or the model's own over the take's there. The drum passes when every hit does.
   Where a hit rings a line louder than the take or strikes too bright or dull, the drum's parts
   are rendered alone (`Parts`: the bands, each table, the tick) and each is read at that pitch
   against the whole: the part a fix goes to, and its line.
5. The four pictures of every hit (mxm-drum-machine's `ab_plot.py`), listed: look at each before
   the drum goes up; the gate reads numbers, not what a picture shows.
6. A drum that passes, or goes up with `--override` and its reason (shown on the page), joins the
   page in <site>, its measures under each hit; `ab_serve.py <site>` serves it.

Local only: the recordings are third-party, research-only, and nothing here writes them anywhere
but the local site.
"""

import argparse
import ctypes
import json
import os
import re
import subprocess
import sys
import time
import wave
from pathlib import Path

import numpy as np
from scipy.signal import butter, find_peaks, sosfiltfilt

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]


def find_workspace():
    """The folder the other repositories sit in: `$MXM_WORKSPACE`, else the nearest one above this
    repository holding mxm-tools (a worktree beside it has none above it)."""
    if os.environ.get("MXM_WORKSPACE"):
        return Path(os.environ["MXM_WORKSPACE"])
    for p in REPO.parents:
        if (p / "tools" / "mxm-tools").is_dir():
            return p
    return REPO.parent


WORKSPACE = find_workspace()
FIT = REPO / "target" / "release" / "examples" / "model_drums_kick_synth_fit.exe"
LISTEN = WORKSPACE / "tools" / "mxm-tools" / "target" / "release" / "listen.exe"
PAGE_TOOLS = WORKSPACE / "instruments" / "mxm-drum-machine" / "crates" / "mxm-drum-machine-dsp"
STRENGTHS = ("soft", "middle", "hard")

# How far past the takes' own each measure may go before the hit fails (missing lines, dB louder,
# the strike's highs in dB either way) or is flagged (the octaves, coarse: a single window decides).
MARGINS = {"missing": 2, "louder_db": 10.0, "strike_db": 3.0, "octave_db": 8.0, "pitch": 0.03,
           "sustain_db": 8.0}

# Where the take is down to its noise floor, the model's highs stand at least this far under it, dB:
# the recording's hiss is not the drum (the owner, 2026-10-13: "this sounds like you have recreated
# som recording hiss on the model", on the soft kick, snare and 18-inch tom). Every take's 4-16 kHz
# falls under 1.3 dB over its last second; the models sat within 6 dB of it, the approved toms too.
FLOOR_UNDER_DB = 10.0
# From 2 kHz: read from 4, the snare's soft hit passed while its 2.3-3.5 kHz band rang the hiss to its
# end (2026-10-13). Band by band, each against the take's own floor in it (2026-10-16).
HISS_BANDS = [(2000, 4000), (4000, 8000), (8000, 16000)]
# A band is read only where the take has sat at its floor this long before its end: a floor, not the
# last of a ring the file cuts (the ride edge's 2-4 kHz, still falling at 10 s, 2026-10-16).
HISS_FLOOR_S = 1.2
HISS_AFTER_S = 0.5
# A band of the take is at its floor only where its level falls slower than this over its last
# `HISS_FLOOR_S`, dB/s: the takes' hiss falls under 1.3 dB over its last second (the build's floor,
# `twf_build/metal.rs`).
HISS_FLAT_DB_S = 1.3
# The strike's click: high-passed here, over this long from the onset; a kick's beater peaks 3.5-4.5 ms in.
STRIKE_HZ = 2000
STRIKE_S = 0.005

OCTAVES = [50, 100, 200, 400, 800, 1600, 3200, 6400, 12800]
OCTAVE_TIMES = [0.05, 0.15, 0.3, 0.6, 1.0, 1.5]


def lower_priority():
    """This process and everything it starts below normal: the owner's machine stays usable (the
    owner, 2026-10-11: "stop running so much in parallel, my machine is unusable")."""
    if sys.platform == "win32":
        below_normal = 0x4000
        ctypes.windll.kernel32.SetPriorityClass(ctypes.windll.kernel32.GetCurrentProcess(), below_normal)
    else:
        os.nice(10)


# --- Audio -------------------------------------------------------------------------------------

def read_wav(path):
    """A mono WAV, 32-bit float or 24-bit, as floats."""
    data = Path(path).read_bytes()
    pos, fmt, bits, rate, samples = 12, None, None, None, None
    while pos + 8 <= len(data):
        tag, size = data[pos:pos + 4], int.from_bytes(data[pos + 4:pos + 8], "little")
        body = data[pos + 8:pos + 8 + size]
        if tag == b"fmt ":
            fmt = int.from_bytes(body[:2], "little")
            rate = int.from_bytes(body[4:8], "little")
            bits = int.from_bytes(body[14:16], "little")
        elif tag == b"data":
            if bits == 32:
                samples = np.frombuffer(body, "<f4").astype(np.float64)
            else:
                raw = np.frombuffer(body[:len(body) // 3 * 3], np.uint8).reshape(-1, 3).astype(np.int32)
                ints = raw[:, 0] | raw[:, 1] << 8 | raw[:, 2] << 16
                samples = np.where(ints >= 1 << 23, ints - (1 << 24), ints) / float(1 << 23)
        pos += 8 + size + (size & 1)
    assert samples is not None and fmt in (1, 3, 0xFFFE), path
    return samples, rate


def write_24(path, x, rate):
    ints = np.round(np.clip(x, -1.0, 1.0 - 2 ** -23) * (1 << 23)).astype(np.int32)
    raw = np.stack([ints & 0xFF, (ints >> 8) & 0xFF, (ints >> 16) & 0xFF], axis=1).astype(np.uint8)
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(3)
        w.setframerate(rate)
        w.writeframes(raw.tobytes())


def decode(path, channel, rate):
    raw = subprocess.run(["ffmpeg", "-v", "quiet", "-i", path, "-af", f"pan=mono|c0=c{channel}",
                          "-f", "f32le", "-acodec", "pcm_f32le", "-ar", str(rate), "-"],
                         capture_output=True, check=True).stdout
    return np.frombuffer(raw, "<f4").astype(np.float64)


def onset(x):
    """The first sample within 40 dB of the peak."""
    return int(np.argmax(np.abs(x) >= 0.01 * np.abs(x).max()))


def from_onset(x):
    return x[onset(x):]


def body(x, rate):
    """The listener's body loudness, unweighted: the mean power of the 5 ms windows of the first
    second within 20 dB of the loudest."""
    w = rate // 200
    p = np.array([np.mean(x[i:i + w] ** 2) for i in range(0, min(len(x), rate) - w, w)])
    return np.sqrt(p[p >= 0.01 * p.max()].mean())


# --- Measures ----------------------------------------------------------------------------------

def octave_miss(m, o, rate):
    """The largest octave miss over 0.05-1.5 s, 100 ms windows, where the take stands within 40 dB
    of its loudest window there; and where."""
    def rows(x):
        out = []
        for t in OCTAVE_TIMES:
            seg = x[int(t * rate):int((t + 0.1) * rate)]
            if len(seg) < 256:
                out.append(None)
                continue
            s = np.abs(np.fft.rfft(seg * np.hanning(len(seg)))) ** 2
            f = np.fft.rfftfreq(len(seg), 1 / rate)
            out.append([10 * np.log10(s[(f >= a) & (f < b)].sum() + 1e-20) for a, b in zip(OCTAVES, OCTAVES[1:])])
        return out
    rm, ro = rows(m), rows(o)
    top = max(max(r) for r in ro if r)
    worst = (0.0, 0.0, 0)
    for t, a, b in zip(OCTAVE_TIMES, rm, ro):
        if a and b:
            for lo, x, y in zip(OCTAVES, a, b):
                if y > top - 40 and abs(x - y) > abs(worst[0]):
                    worst = (x - y, t, lo)
    return worst


def louder_lines(m, o, rate):
    """Lines of either sound (40-400 Hz, 0.1-1.1 s, a second's Hann) the model rings 6 dB or more
    over the take, among the five strongest of each, within 30 dB of the strongest: (Hz, dB)."""
    def spectrum(x):
        seg = x[int(0.1 * rate):int(1.1 * rate)]
        s = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 20)) ** 2
        return np.fft.rfftfreq(1 << 20, 1 / rate), 10 * np.log10(s + 1e-30)
    fm, sm = spectrum(m)
    fo, so = spectrum(o)
    band = (fo > 40) & (fo < 400)
    def peaks(f, s):
        k = np.where(band)[0]
        pk, _ = find_peaks(s[k], prominence=6)
        return [f[k][q] for q in sorted(pk, key=lambda q: -s[k][q])[:5]]
    at = lambda f, s, hz: s[(f > hz - 1.5) & (f < hz + 1.5)].max()
    strongest = max(sm[band].max(), so[band].max())
    found = {}
    for hz in peaks(fm, sm) + peaks(fo, so):
        d = at(fm, sm, hz) - at(fo, so, hz)
        if d >= 6 and at(fm, sm, hz) > strongest - 30 and all(abs(hz - h) > 3 for h in found):
            found[hz] = d
    return sorted(found.items())


# A sizzle cymbal's rattle: its rivets kicked loose again and again, the top of the ring jumping
# back up a few dB at random a few times a second (the owner, 2026-10-19: "high frequency sizzle
# that goes in and out", "sizzle or metallic rattle"). Read in 4-16 kHz, 5 ms frames, about the
# frames' 1 s running median, from 0.5 to 4 s: a kick is a rise of 3 dB or more within 20 ms from
# the low of the 30 ms before it, kicks at least 80 ms apart.
RATTLE_HZ = (4000.0, 16000.0)
RATTLE_FRAME_S = 0.005
RATTLE_SPAN_S = (0.5, 4.0)
RATTLE_KICK_DB = 3.0


def rattle(x, rate):
    """The rattle in `x` from its onset: (kicks a second, their median rise in dB, the level's
    scatter about its running median in dB, its wander about its decay in dB); None where the ring
    is too short to read."""
    y = sosfiltfilt(butter(4, RATTLE_HZ, btype="band", fs=rate, output="sos"), x)
    n = int(RATTLE_FRAME_S * rate)
    k = len(y) // n
    return rattle_of_frames(10 * np.log10(np.mean(y[:k * n].reshape(k, n) ** 2, axis=1) + 1e-20))


def rattle_of_frames(e):
    """`rattle`'s reading of the top's level in its frames, dB."""
    from scipy.signal import find_peaks, medfilt
    k = len(e)
    a, b = int(RATTLE_SPAN_S[0] / RATTLE_FRAME_S), min(k, int(RATTLE_SPAN_S[1] / RATTLE_FRAME_S))
    if b - a < 100:
        return None
    r = e - medfilt(e, 2 * int(0.5 / RATTLE_FRAME_S) + 1)
    seg = np.convolve(r, np.ones(3) / 3, mode="same")[a:b]
    rise = seg[4:] - np.array([seg[max(0, j - 6):j + 1].min() for j in range(len(seg) - 4)])
    peaks, found = find_peaks(rise, height=RATTLE_KICK_DB, distance=int(0.08 / RATTLE_FRAME_S))
    kicks = len(peaks) / ((b - a) * RATTLE_FRAME_S)
    # The wander: the level over 50 ms about a smooth decay (a parabola in dB over the span), which
    # the running median's scatter does not see: a slow lift of the whole top, standing on the
    # recording's floor late in a ring.
    slow = np.convolve(e, np.ones(10) / 10, mode="same")[a:b]
    t = np.arange(len(slow))
    wander = float(np.std(slow - np.polyval(np.polyfit(t, slow, 2), t)))
    return (kicks, float(np.median(found["peak_heights"])) if len(peaks) else 0.0, float(np.std(seg)),
            wander)


def hiss_bands(m, o, rate):
    """The model's highs where the take is down to its floor, band by band (`HISS_BANDS`): in each band,
    once the take's own level there has been within 3 dB of its last 0.5 s for `HISS_AFTER_S`, the
    model's level there against that floor, dB, its loudest 200 ms window, and when the take came down:
    {band: (dB, s)}. A take that rings to its end in a band (a ride, the sizzles), or reaches its last
    level less than `HISS_FLOOR_S` before its end, is not read there: its last level is its ring, not
    its hiss (2026-10-16; read as one 2-16 kHz band, the crash choke's takes were "down" at 1 s by
    their highs while their 2-3.5 kHz rang to 2.4 s, and a model ringing with them failed). Nor is one
    still falling over its last `HISS_FLOOR_S` faster than `HISS_FLAT_DB_S`: a sizzle's rivets fall a
    little to the end of its file, within 3 dB of their last level for seconds, and cut as its hiss
    the sizzle ride mallet's model went silent from 2.5 s where its take rings to 10 s (2026-10-20).
    A model's ring passes through the floor's level on its way down. A window's level is its mean bin
    power over the window's sum of squares, the same for a noise read over 0.2 s or 0.5 s (the owner,
    2026-10-24: "yes"): a bin's power alone grows with the window, and the 200 ms windows read white
    noise 4.2 dB under the 0.5 s floor of the same noise, so the take was "down" while still about 7 dB
    over its floor and a model ringing with it failed. The take is read to its own end, the model to
    its own (2026-10-24): the long cymbals' models render 10 s where their takes run 17-21 s, and read
    at the shorter one's end, the sizzle ride mallet's floor was its ring, 20-23 dB over its hiss."""
    def level(x, a, b, lo, hi):
        seg = x[int(a * rate):int(b * rate)]
        w = np.hanning(len(seg))
        s = np.abs(np.fft.rfft(seg * w)) ** 2 / np.sum(w ** 2)
        f = np.fft.rfftfreq(len(seg), 1 / rate)
        return 10 * np.log10(s[(f >= lo) & (f < hi)].mean() + 1e-30)
    end, m_end = len(o) / rate, len(m) / rate
    out = {}
    if min(end, m_end) < 1.0:
        return out
    for lo, hi in HISS_BANDS:
        floor = level(o, end - 0.5, end, lo, hi)
        down = next((t for t in np.arange(0.3, end - 0.2, 0.1) if level(o, t, t + 0.2, lo, hi) - floor <= 3), None)
        if down is None or down > end - HISS_FLOOR_S:
            continue
        ts = np.arange(end - HISS_FLOOR_S, end - 0.25 + 1e-9, 0.25)
        if len(ts) >= 3 and np.polyfit(ts, [level(o, t, t + 0.25, lo, hi) for t in ts], 1)[0] < -HISS_FLAT_DB_S:
            continue
        there = [level(m, t, t + 0.2, lo, hi) - floor for t in np.arange(down + HISS_AFTER_S, m_end - 0.2, 0.1)]
        if there:
            out[(lo, hi)] = (max(there), float(down))
    return out


def hiss(m, o, rate):
    """`hiss_bands`' worst band, dB over the take's floor; None where no band of the take comes down
    to its floor while the model sounds."""
    bands = hiss_bands(m, o, rate)
    return max((db for db, _ in bands.values()), default=None)


# A take's sustain: the share of its energy from `SUSTAIN_FROM_S` on, in the bands over 250 Hz (under
# them a take holds other drums ringing and the room: the snare edge's soft take, a 40 Hz hum as loud
# late as its body), the model's against the take's, dB. Without it the gate passed a brush's flutter
# modelled as a 50 ms click against a 6 s gesture, and a release 15 dB under its take from 150 ms
# (2026-10-22): every other measure reads the first second or the lines. Weighed by energy, a quiet
# tail a model leaves a little short does not count against a sound heard whole: read as the median
# of quarter-seconds instead, 21 of 51 approved layers (toms, brushes, the ride mallet) failed.
SUSTAIN_FROM_S = 0.15
SUSTAIN_HZ = 250.0


def sustain(m, o, rate):
    """The model's share of its energy over `SUSTAIN_HZ` from `SUSTAIN_FROM_S` against the take's, dB,
    to where both run (the page renders a model 10 s at most, and a ride's take rings longer); None
    where they are too short."""
    end = min(len(o), len(m))
    if end < int(2 * SUSTAIN_FROM_S * rate):
        return None
    sos = butter(4, SUSTAIN_HZ, btype="high", fs=rate, output="sos")
    def share(x):
        y = sosfiltfilt(sos, x[:end]) ** 2
        return np.sum(y[int(SUSTAIN_FROM_S * rate):]) / max(np.sum(y), 1e-30)
    return float(10 * np.log10(max(share(m), 1e-12) / max(share(o), 1e-12)))


# The strike's lines, both ways: the owner's "cowbell", "ding", "gong", "ping" and "a fine ping the
# model is missing" were lines in the attack (2026-10-19 to 10-21), which `louder_lines` (40-400 Hz
# from 0.1 s) never sees. A Hann over each window (`ATTACK_WINDOWS`: the strike's ring 300 Hz-8 kHz
# over 10-250 ms, its top 2-16 kHz over its first 60 ms); each sound's eight strongest lines standing
# `ATTACK_PROMINENCE_DB` over their surroundings, within `ATTACK_SPAN_DB` of the louder's strongest,
# and the other's level at each, its strongest within 0.4 %.
ATTACK_WINDOWS = [(0.01, 0.25, 300.0, 8000.0), (0.0, 0.06, 2000.0, 16000.0)]
ATTACK_PROMINENCE_DB = 8.0
ATTACK_SPAN_DB = 30.0
ATTACK_OVER_DB = 10.0


def attack_lines(m, o, rate):
    """The strike's lines in each window: `[(window, [(Hz, model dB, take dB)] for the model's lines,
    [(Hz, take dB, model dB)] for the take's)]`, dB against the louder's strongest line there."""
    out = []
    for t0, t1, lo, hi in ATTACK_WINDOWS:
        def spectrum(x):
            seg = x[int(t0 * rate):int(t1 * rate)]
            s = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 18)) ** 2
            return np.fft.rfftfreq(1 << 18, 1 / rate), 10 * np.log10(s + 1e-30)
        f, sm = spectrum(m)
        _, so = spectrum(o)
        k = np.where((f > lo) & (f < min(hi, 0.45 * rate)))[0]
        top = max(sm[k].max(), so[k].max())
        res = max(2.0 / (t1 - t0), 1.5)
        at = lambda s_, hz: s_[(f >= hz - max(res, 0.004 * hz)) & (f <= hz + max(res, 0.004 * hz))].max() - top
        def strongest(s_):
            pk, _ = find_peaks(s_[k], prominence=ATTACK_PROMINENCE_DB)
            return [f[k][q] for q in sorted(pk, key=lambda q: -s_[k][q])[:8] if s_[k][q] > top - ATTACK_SPAN_DB]
        out.append(((t0, t1, lo, hi), [(hz, at(sm, hz), at(so, hz)) for hz in strongest(sm)],
                    [(hz, at(so, hz), at(sm, hz)) for hz in strongest(so)]))
    return out


def strike_highs(m, o, rate):
    """The model's click over the take's, dB: the energy above `STRIKE_HZ`, high-passed (fourth
    order, both ways) before it is cut to the first `STRIKE_S`. Read from the bare first 3 ms, the
    window's edges spread a drum's thump over the highs: Big Rusty's kick, whose tick fired 13-14 dB
    over its take's click, read within 2 dB, and a snare 3.5-7 dB over read 1-4 dB dull (2026-10-14)."""
    def highs(x):
        h = sosfiltfilt(butter(4, STRIKE_HZ, btype="high", fs=rate, output="sos"), x[:int(0.03 * rate)])
        return 10 * np.log10(np.sum(h[:int(STRIKE_S * rate)] ** 2) + 1e-30)
    return highs(m) - highs(o)


# The rest pitch read on its lines (the owner, 2026-10-24). The listener's rest pitch is the lowest of
# the 160-400 ms modes its ESPRIT keeps, which flips with a few dB on a line: the sidestick's soft read
# 51, 76, 387, 239 and 233 Hz over ten versions while its take's 153 Hz line stood within 5 dB of the
# take's in each, and of the twelve resolver builds' rest failures, half came back at another wrong
# pitch on a second build whose levels were close. Where the listener reads the model's rest off the
# take's, the two lines are read in both instead, each in a narrow band about it (`REST_BAND` of its
# pitch each side, at least `REST_BAND_HZ`; a line `REST_DETUNE` off it is still it), body-matched,
# over the listener's window `REST_S`: the hit fails where the take's line stands `REST_DB` under the
# take's in the model, or the model rings the other line `REST_DB` over the take's there, each past the
# two takes' own.
REST_S = (0.16, 0.40)
REST_BAND = 0.01
REST_BAND_HZ = 1.0
REST_DETUNE = 0.02
REST_DB = 6.0


def line_level(x, hz, rate, detune=0.0):
    """`x`'s level at `hz` over `REST_S`, dB: a narrow band about it (second order, both ways) over the
    first second, its mean power there; the loudest of such bands from `hz` off by up to `detune`."""
    seg = x[:int(1.0 * rate)]
    a, b = int(REST_S[0] * rate), int(REST_S[1] * rate)
    best = -300.0
    for c in hz * (1 + np.linspace(-detune, detune, 1 + 2 * int(round(detune / 0.005)))):
        w = max(REST_BAND * c, REST_BAND_HZ)
        y = sosfiltfilt(butter(2, [c - w, c + w], btype="band", fs=rate, output="sos"), seg)
        best = max(best, 10 * np.log10(np.mean(y[a:b] ** 2) + 1e-30))
    return float(best)


def rest_lines(m, o, rate, rest):
    """Where the listener reads `m`'s rest pitch off `o`'s, `rest` (the take's Hz, `m`'s Hz): the take's
    line in `m` against `o` (the model's line within `REST_DETUNE` of it) and `m`'s own line against
    `o` at that pitch, dB; None where the listener reads the same rest in both."""
    if rest is None:
        return None
    ref, got = rest
    return {"ref": ref, "got": got,
            "under": line_level(m, ref, rate, REST_DETUNE) - line_level(o, ref, rate),
            "over": line_level(m, got, rate) - line_level(o, got, rate, REST_DETUNE)}


# --- Where a fault comes from ------------------------------------------------------------------

class Parts:
    """The drum's parts, each rendered alone from a copy of the build: the bands without the stick's
    tick (the tables muted, the tick at 0), and each table (the metal 79 dB down, the other tables
    muted).
    The fit matches each render to the take's loudness, so each part's own gain is read back by least
    squares against the whole render: the voice, its kit and its room are linear, and what the parts
    leave of the whole is the tick."""

    def __init__(self, fit, manifest, build, drum, work):
        self.fit, self.manifest, self.drum, self.work = fit, manifest, drum, work / "parts"
        self.src = Path(build) / drum
        self.named = (self.src / "fit-named.tsv").read_text(encoding="utf-8")
        self.tables = [t for t in ("t1", "t2", "t3", "t4")
                       if self.value(f"{t}_db") is not None and self.value(f"{t}_db") > -79.9]
        metal = self.src / "metal.tsv"
        # The bands' exact lines, the hardest's (`exact`, i, Hz, dB, trim) and the softer tones'
        # (`softer_exact`, reading, i, Hz, dB, trim); one trimmed away is not there.
        self.exact = []
        for r in metal.read_text(encoding="utf-8").splitlines() if metal.exists() else []:
            f = r.split("\t")
            at = {"exact": 2, "softer_exact": 3}.get(f[0])
            if at is not None and float(f[at]) > 0 and (len(f) <= at + 2 or float(f[at + 2]) > -120):
                self.exact.append(float(f[at]))
        self.renders = None

    def value(self, key):
        m = re.search(rf"^{re.escape(key)}\t(\S+)", self.named, re.M)
        return float(m.group(1)) if m else None

    def lines(self, t):
        """A table's lines: (overtone, Hz), its root by each overtone's ratio."""
        root = self.value(f"{t}_hz")
        return [(j, root * self.value(f"{t}o{j}_ratio")) for j in range(1, 9)
                if self.value(f"{t}o{j}_ratio") is not None and (self.value(f"{t}o{j}_db") or 0) > -79.9]

    def name(self, t):
        return f"table {t[1]} (root {self.value(f'{t}_hz'):.1f} Hz)"

    def table_of(self, name):
        return next((t for t in self.tables if self.name(t) == name), None)

    def render(self):
        if self.renders is not None:
            return self.renders
        import shutil
        variants = {"the bands": ({f"{t}_db" for t in self.tables}, True)}
        for t in self.tables:
            variants[self.name(t)] = ({"metal_db"} | {f"{u}_db" for u in self.tables if u != t}, False)
        self.renders = {}
        for k, (name, (muted, no_tick)) in enumerate(variants.items()):
            d = self.work / f"part{k}"
            if d.exists():
                shutil.rmtree(d)
            shutil.copytree(self.src, d / "build" / self.drum)
            # The metal at -80 dB is off, and with it the softer hits' own table readings: -79 keeps
            # them, 79 dB down.
            text = re.sub(r"^(\S+)\t\S+$",
                          lambda m: (f"{m[1]}\t-79" if m[1] == "metal_db" else f"{m[1]}\t-80") if m[1] in muted
                          else m[0], self.named, flags=re.M)
            (d / "build" / self.drum / "fit-named.tsv").write_text(text, encoding="utf-8")
            metal = d / "build" / self.drum / "metal.tsv"
            # Every reading's tick, the softer ones' too (`softer` slot velocity tick): with only the
            # hardest's off, a soft or middle hit's tick was read as the bands'.
            if no_tick and metal.exists():
                text = re.sub(r"^strike\t\S+$", "strike\t0", metal.read_text(encoding="utf-8"), flags=re.M)
                metal.write_text(re.sub(r"^(softer\t\S+\t\S+)\t\S+$", r"\1\t0", text, flags=re.M),
                                 encoding="utf-8")
            subprocess.run([str(self.fit), self.manifest, "page", "--drum", self.drum, "--rung", "14", "--from",
                            str(d / "build"), "--site", str(d / "render")], check=True, capture_output=True)
            self.renders[name] = d / "render" / "audio"
        return self.renders

    def split(self, j, whole):
        """Hit j's parts on the whole render's scale, the tick last (what the parts leave), and how
        much of the whole's power the rendered parts explain."""
        alone = {}
        for name, audio in self.render().items():
            path = audio / f"{j + 1:03d}-model.wav"
            if path.exists():
                x, _ = read_wav(path)
                alone[name] = np.pad(x, (0, max(0, len(whole) - len(x))))[:len(whole)]
        names = list(alone)
        a, *_ = np.linalg.lstsq(np.stack([alone[n] for n in names], axis=1), whole, rcond=None)
        out = {n: g * alone[n] for n, g in zip(names, a)}
        rest = whole - sum(out.values())
        out["the tick"] = rest
        explained = 1 - np.sum(rest ** 2) / np.sum(whole ** 2)
        return out, explained

    def nearest(self, name, hz):
        """The part's own line nearest `hz`, within 3 Hz: (overtone, Hz) of a table's line, (None, Hz)
        of a band's exact line, or None."""
        t = self.table_of(name)
        pool = self.lines(t) if t else [(None, h) for h in self.exact] if name == "the bands" else []
        near = min(pool, key=lambda p: abs(p[1] - hz), default=None)
        return near if near is not None and abs(near[1] - hz) <= 3 else None


def sources(parts, j, whole, onset, gain, o, model, rate):
    """Where the hit's louder lines and the strike's highs come from: each part alone against the
    whole model at that pitch (0 dB: it is all that part), loudest first. `{"explained", "lines":
    [{"hz", "over", "parts": [{"part", "table", "overtone", "line_hz", "db"}]}], "strike": {"over",
    "parts": [{"part", "db"}]} or None}`."""
    split, explained = parts.split(j, whole)
    cut = {n: x[onset:] * gain for n, x in split.items()}
    m = whole[onset:] * gain
    def spectrum(x):
        seg = x[int(0.1 * rate):int(1.1 * rate)]
        s = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 20)) ** 2
        return np.fft.rfftfreq(1 << 20, 1 / rate), 10 * np.log10(s + 1e-30)
    f, sm = spectrum(m)
    spectra = {n: spectrum(x)[1] for n, x in cut.items()}
    at = lambda s, hz: s[(f > hz - 1.5) & (f < hz + 1.5)].max()
    lines = []
    for hz, d in model["louder"]:
        if d < 6:
            continue
        whole_db = at(sm, hz)
        found = []
        for n, s in spectra.items():
            near = parts.nearest(n, hz)
            found.append({"part": n, "table": parts.table_of(n), "overtone": near[0] if near else None,
                          "line_hz": near[1] if near else None, "db": float(at(s, hz) - whole_db)})
        lines.append({"hz": float(hz), "over": float(d), "parts": sorted(found, key=lambda p: -p["db"])})
    strike = None
    if abs(model["strike_db"]) > 3:
        strike = {"over": float(model["strike_db"]),
                  "parts": sorted(({"part": n, "db": float(strike_highs(x, o, rate))} for n, x in cut.items()),
                                  key=lambda p: -p["db"])}
    return {"explained": float(explained), "lines": lines, "strike": strike}


def said(found):
    """`sources`' finding as text."""
    out = [f"the parts explain {100 * found['explained']:.1f} % of the model's power"]
    def part(p):
        own = ", its line at {:.1f} Hz".format(p["line_hz"]) if p["line_hz"] else ""
        return f"{p['part']}{own} {p['db']:+.0f}"
    for line in found["lines"]:
        out.append(f"{line['hz']:.0f} Hz ({line['over']:+.0f} dB over the take): "
                   + "; ".join(part(p) for p in line["parts"]))
    if found["strike"]:
        out.append(f"the strike's highs ({found['strike']['over']:+.0f} dB against the take), each part's "
                   "against the take: " + "; ".join(f"{p['part']} {p['db']:+.0f}" for p in found["strike"]["parts"]))
    return out


def listened(listen, ref, cand, md):
    """The listener's report: lines the take rings and the model lacks, the rest pitches when they
    differ, and its top findings."""
    subprocess.run([str(listen), "compare", str(ref), str(cand), "--family", "percussive",
                    "--md", str(md), "--quiet"], capture_output=True)
    text = Path(md).read_text(encoding="utf-8") if Path(md).exists() else ""
    line = next((l for l in text.splitlines() if l.startswith("- lines the reference")), "")
    missing = [v.strip() for v in line.split("floor): ")[-1].split(",") if v.strip()] if line else []
    rest = re.search(r"Rest pitch, 160–400 ms: ([\d.]+) → ([\d.]+) Hz", text)
    top = re.findall(r"^\d+\. \*\*(.+?)\*\*: (.+?)(?:; with it|; also at|$)", text, re.M)[:5]
    return missing, (float(rest.group(1)), float(rest.group(2))) if rest else None, top


def measure(m, o, rate, listen, work, name):
    a, b = work / f"{name}-ref.wav", work / f"{name}-cand.wav"
    common = 0.89 / max(np.abs(m).max(), np.abs(o).max(), 1e-9)
    write_24(a, o * common, rate)
    write_24(b, m * common, rate)
    missing, rest, top = listened(listen, a, b, work / f"{name}.md")
    return {"missing": missing, "rest": rest, "top": top, "louder": louder_lines(m, o, rate),
            "strike_db": strike_highs(m, o, rate), "octave": octave_miss(m, o, rate), "hiss": hiss(m, o, rate),
            "sustain": sustain(m, o, rate), "attack": attack_lines(m, o, rate)}


# --- The verdict -------------------------------------------------------------------------------

def verdict(model, takes):
    """What fails (it keeps the hit off the page) and what is flagged, against the takes' own."""
    fails, flags = [], []
    if len(model["missing"]) > len(takes["missing"]) + MARGINS["missing"]:
        fails.append(f"lacks {len(model['missing'])} of the take's ringing lines "
                     f"({', '.join(model['missing'][:6])} Hz), where two takes differ by {len(takes['missing'])}")
    take_louder = [hz for hz, _ in takes["louder"]]
    for hz, d in model["louder"]:
        if d >= MARGINS["louder_db"] and all(abs(hz - h) > 3 for h in take_louder):
            fails.append(f"rings {hz:.0f} Hz {d:+.0f} dB over the take")
        elif d >= 6:
            flags.append(f"{hz:.0f} Hz {d:+.0f} dB over the take")
    room = max(abs(takes["strike_db"]), 2.0) + MARGINS["strike_db"]
    if abs(model["strike_db"]) > room:
        what = "clicks" if model["strike_db"] > 0 else "strikes dull"
        fails.append(f"{what}: the strike's highs {model['strike_db']:+.0f} dB against the take "
                     f"(two takes {takes['strike_db']:+.0f})")
    if takes["rest"] is None and model["rest"] is not None:
        ref, got = model["rest"]
        if abs(got / ref - 1) > MARGINS["pitch"]:
            lines, own = model["rest_lines"], takes.get("rest_lines") or {"under": 0.0, "over": 0.0}
            said = f"rests at {got:.0f} Hz where the take rests at {ref:.0f} Hz"
            wrong = []
            if lines["under"] < -(REST_DB + max(0.0, -own["under"])):
                wrong.append(f"{said}: the take's {ref:.0f} Hz line stands {lines['under']:+.0f} dB against the "
                             f"take's in it, 160-400 ms (two takes {own['under']:+.0f})")
            if lines["over"] > REST_DB + max(0.0, own["over"]):
                wrong.append(f"{said}: its {got:.0f} Hz line stands {lines['over']:+.0f} dB against the take's "
                             f"there, 160-400 ms (two takes {own['over']:+.0f})")
            fails += wrong
            if not wrong:
                flags.append(f"the listener reads its rest at {got:.0f} Hz where the take rests at {ref:.0f} Hz; "
                             f"on the lines, the take's {ref:.0f} Hz stands {lines['under']:+.0f} dB in it and its "
                             f"{got:.0f} Hz {lines['over']:+.0f} dB against the take's (two takes "
                             f"{own['under']:+.0f}, {own['over']:+.0f})")
    if model.get("hiss") is not None and model["hiss"] > -FLOOR_UNDER_DB:
        fails.append(f"rings the recording's hiss: its highs where the take is down to its floor stand "
                     f"{model['hiss']:+.0f} dB against it (at most {-FLOOR_UNDER_DB:.0f})")
    if model.get("sustain") is not None:
        room = abs(takes.get("sustain") or 0.0) + MARGINS["sustain_db"]
        if model["sustain"] < -room:
            fails.append(f"too short: {model['sustain']:+.0f} dB under the take over its sustain "
                         f"(two takes {takes.get('sustain') or 0.0:+.0f})")
        elif model["sustain"] > room:
            flags.append(f"its sustain {model['sustain']:+.0f} dB over the take's (two takes "
                         f"{takes.get('sustain') or 0.0:+.0f})")
    yard = {w: max((me - take for _, me, take in mine), default=0.0) for w, mine, _ in takes.get("attack") or []}
    for w, mine, _ in model.get("attack") or []:
        when = f"{1000 * w[0]:.0f}-{1000 * w[1]:.0f} ms"
        room = ATTACK_OVER_DB + max(yard.get(w, 0.0), 0.0)
        for hz, me, take in mine:
            if me - take >= room:
                flags.append(f"a line in the strike ({when}): {hz:.0f} Hz {me - take:+.0f} dB over the take "
                             f"(two takes' worst {yard.get(w, 0.0):+.0f})")
    miss, t, lo = model["octave"]
    if abs(miss) > abs(takes["octave"][0]) + MARGINS["octave_db"]:
        flags.append(f"its {lo}-{2 * lo} Hz octave {miss:+.0f} dB at {t} s (two takes {takes['octave'][0]:+.0f})")
    return fails, flags


# --- The page ----------------------------------------------------------------------------------

def esc(s):
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace('"', "&quot;")


# The page opens on the drums: a title, then the hits, each hit's pictures collapsed under it (the
# owner, 2026-10-16: "I dont need all the text in the start. Just the drum hits, graphs etc.", and of
# the pictures "these need to be collapsed when opening"). The header is sticky, and a paragraph in it
# covered the pictures.
LEDE = """<h1>Drums: the models against the recordings</h1>"""

EXTRA_CSS = """nav a.on { color:var(--text); text-decoration:underline; text-underline-offset:4px; }
nav .left { color:var(--muted); font-weight:500; font-size:13px; }
.next { display:inline-block; margin-top:14px; color:var(--accent); font-weight:600; text-decoration:none; }
.counts-today { color:var(--muted); font-size:12px; }
.override { font-size:13px; border-left:3px solid var(--accent); padding-left:6px; margin:6px 0; }
"""

EXTRA_JS = """<script>
const sections = [...document.querySelectorAll('main section')];
function showSection() {
  const want = decodeURIComponent(location.hash.slice(1));
  const pick = want === 'all' ? null : (sections.find(s => s.id === want) || sections[0]);
  sections.forEach(s => { s.hidden = pick !== null && s !== pick; });
  document.querySelectorAll('nav a').forEach(a =>
    a.classList.toggle('on', a.getAttribute('href') === '#' + (pick ? pick.id : 'all')));
}
window.addEventListener('hashchange', () => { showSection(); window.scrollTo(0, 0); });
showSection();
function renderNav() {
  document.querySelectorAll('nav a[data-section]').forEach(a => {
    const rows = [...document.querySelectorAll('#' + a.dataset.section + ' .row')];
    const left = rows.filter(r => (review[r.dataset.id] || { status: 'review' }).status !== 'approved').length;
    a.querySelector('.left').textContent = left ? ` ${left}` : ' \\u2713';
  });
}
</script>
"""


def template(tools):
    s = (tools / "examples" / "drum_machine_ab_page.rs").read_text(encoding="utf-8")
    start = s.index('const TEMPLATE: &str = r##"') + len('const TEMPLATE: &str = r##"')
    return s[start:s.index('"##;', start)]


def sub(s, old, new):
    assert s.count(old) == 1, old[:80]
    return s.replace(old, new)


def measures_html(model, takes):
    lines = (f"Ringing lines the take has and the model lacks: {len(model['missing'])} (two takes "
             f"differ by {len(takes['missing'])}).")
    louder = ", ".join(f"{hz:.0f} Hz {d:+.0f} dB" for hz, d in model["louder"]) or "none"
    lines = model.get("rest_lines")
    pitch = ("Rings at the take&rsquo;s pitch." if model["rest"] is None
             else f"The listener reads its rest at {model['rest'][1]:.0f} Hz where the take rests at "
             f"{model['rest'][0]:.0f} Hz" + (" (two takes disagree on a pitch here)" if takes["rest"] else "")
             + (f"; on the lines, the take&rsquo;s stands {lines['under']:+.0f} dB in it and its own "
                f"{lines['over']:+.0f} dB against the take&rsquo;s." if lines else "."))
    hiss_text = ("" if model.get("hiss") is None else
                 f" Its highs where the recording is down to its hiss: {model['hiss']:+.0f} dB against it.")
    if model.get("sustain") is not None:
        hiss_text += f" Its sustain {model['sustain']:+.0f} dB against the take&rsquo;s."
    return (f"{lines} Lines louder than the take: {louder}. The strike&rsquo;s highs "
            f"{model['strike_db']:+.0f} dB (two takes {takes['strike_db']:+.0f}). {pitch} Octaves: at most "
            f"{abs(model['octave'][0]):.0f} dB off (two takes {abs(takes['octave'][0]):.0f}).{hiss_text}")


def write_page(site, tools, state):
    version = str(int(time.time()))
    sections, mapping, pitches = [], [], {}
    for drum, d in state.items():
        rows = ""
        for h in d["hits"]:
            ident = h["id"]
            mapping.append({"id": ident, "label": h["label"], "machine": d["kit"], "voice": f"layer {h['layer']}"})
            pitches[ident] = d["body_hz"]
            a, b = f"{ident:03d}-model.wav?v={version}", f"{ident:03d}-original.wav?v={version}"
            figures = "".join(
                f'<div class="figure"><div class="sheet" data-id="{ident:03d}" data-view="{view}">'
                f'<img src="images/{ident:03d}-{view}.png?v={version}" loading="lazy" alt="{esc(h["label"])} {view}">'
                f'<canvas></canvas></div><div class="tools"><button class="undo">Undo</button>'
                f'<button class="clear">Clear</button><input class="note" placeholder="What is wrong here?">'
                f'<button class="send">Send to Claude</button><span class="status"></span></div></div>'
                for view in ("onset", "cycles", "whole", "spectrogram"))
            rows += (
                f'<article class="row" data-id="{ident}">\n'
                f'  <div class="name"><span class="id">{ident:02d}</span> {esc(h["label"])}'
                f'<div class="voice">layer {h["layer"]}</div><div class="rv-cell" data-id="{ident}"></div></div>\n'
                f'  <div class="play"><button class="pa" data-src="audio/{a}">Model</button>'
                f'<button class="pb" data-src="audio/{b}">Original</button>'
                f'<button class="both" data-first="audio/{a}" data-second="audio/{b}">Both</button></div>\n'
                f'  <div class="source"><span class="counts-today">{h["measures"]}</span></div>\n'
                f'  <details class="wave"><summary>Waveforms and spectrogram</summary>{figures}</details>\n'
                f'</article>\n')
        anchor = re.sub(r"[^a-z0-9]", "", drum.lower())
        why = (f'<p class="override">Here although its checks did not pass: {esc(d["override"])}</p>\n'
               if d.get("override") else "")
        sections.append((anchor, d["label"], why + rows, d["kit"]))
    nav = "".join(f'<a href="#{a}" data-section="{a}">{esc(n)}<span class="left"></span></a>'
                  for a, n, _, _ in sections) + '<a href="#all">All</a>'
    body = ""
    for k, (a, n, rows, kit) in enumerate(sections):
        nxt = sections[(k + 1) % len(sections)]
        body += (f'<section id="{a}"><h2>{esc(n)} <span class="machine">{esc(kit)}</span></h2>\n{rows}'
                 f'<a class="next" href="#{nxt[0]}">Next: {esc(nxt[1])} →</a></section>\n')
    page = template(tools)
    page = sub(page, "<title>Drum A/B</title>", "<title>Drum review</title>")
    # The site's own notes to the owner (`notes.html`), if any, under the title.
    notes = site / "notes.html"
    notes = notes.read_text(encoding="utf-8").strip() if notes.exists() else ""
    h1 = page.index("<h1>")
    page = (page[:h1] + LEDE + (f'\n  <p class="lede">{notes}</p>' if notes else "")
            + page[page.index("</p>", h1) + len("</p>"):])
    page = sub(page, '<option value="all">All drums</option>', '<option value="all">All hits</option>')
    page = sub(page, "#counts {", EXTRA_CSS + "#counts {")
    page = sub(page, "function renderCounts() {", "function renderCounts() {\n  renderNav();")
    page = sub(page, "</script>\n</body>", "</script>\n" + EXTRA_JS + "</body>")
    page = page.replace("{{NAV}}", nav).replace("{{BODY}}", body).replace("{{VERSION}}", version)
    assert "{{" not in page
    (site / "index.html").write_text(page, encoding="utf-8")
    (site / "build.txt").write_text(version, encoding="utf-8")
    (site / "mapping.json").write_text(json.dumps(mapping, indent=1), encoding="utf-8")
    arms = "".join(f"    {k} => Some({hz:.1f}),\n" for k, hz in sorted(pitches.items()))
    (site / "pitches.rs").write_text("pub const fn reference_pitch_hz() {\n" + arms + "    _ => None\n}\n",
                                     encoding="utf-8")


# --- One drum ----------------------------------------------------------------------------------

# A line raised this far over its reading, dB, by its trim or a softer reading's table line: the
# build's raises to fill the gate's "lacks" were the bells, dings and gongs the owner heard
# (2026-10-19 to 10-21; 311 of 332 trims the hand changed it lowered).
RAISED_DB = 6.0


def raised(build, drum, slot):
    """The reading's lines raised over `RAISED_DB` in the patch, as a flag."""
    path = Path(build) / drum / "metal.tsv"
    if not path.exists():
        return []
    rows = [r.split("\t") for r in path.read_text(encoding="utf-8").splitlines()]
    trims = [float(r[4]) for r in rows if r[0] == "exact" and slot == 2 and float(r[2]) > 0]
    trims += [float(r[5]) for r in rows if r[0] == "softer_exact" and r[1] == str(slot) and float(r[3]) > 0]
    lines = [float(r[4]) for r in rows if r[0] == "softer_line" and r[1] == str(slot)]
    up = [v for v in trims + lines if v > RAISED_DB]
    return [f"{len(up)} of its lines raised over {RAISED_DB:.0f} dB (up to {max(up):+.0f}): read them in the "
            f"strike before trusting them"] if up else []


NO_TAKE = {"missing": [], "rest": None, "top": [], "louder": [], "strike_db": 0.0, "octave": (0.0, 0, 0),
           "hiss": None, "sustain": None, "attack": [], "rest_lines": None}


def judge(fit, listen, manifest, build, drum, work, label, say=print):
    """The drum rendered from `build` into `work` and each hit judged, `say`ing what it finds: a list
    of `{"j", "layer", "label", "model", "yard", "fails", "flags", "sources", "m", "o", "rate"}`, `m`
    and `o` the model and its take from their onsets, matched in body loudness; and the body pitch."""
    work.mkdir(parents=True, exist_ok=True)
    say(f"== {drum}: rendering its layers from {build}")
    subprocess.run([str(fit), manifest, "page", "--drum", drum, "--rung", "14", "--from",
                    str(build), "--site", str(work / "render")], check=True, capture_output=True)
    rendered = json.loads((work / "render" / "ab-mapping.json").read_text(encoding="utf-8"))
    layers = [int(re.search(r"layer (\d+)", e["label"]).group(1)) for e in rendered]
    body_hz = float(re.search(r"body ([\d.]+) Hz", rendered[0].get("note", "body 0 Hz")).group(1))
    rows = [r.split("\t") for r in Path(manifest).read_text(encoding="utf-8").splitlines()
            if r and not r.startswith("#")]
    parts = Parts(fit, manifest, build, drum, work)
    hits = []
    for j, layer in enumerate(layers):
        whole, rate = read_wav(work / "render" / "audio" / f"{j + 1:03d}-model.wav")
        o, _ = read_wav(work / "render" / "audio" / f"{j + 1:03d}-original.wav")
        takes = sorted((r for r in rows if r[0] == drum and int(r[2]) == layer), key=lambda r: int(r[3]))
        second = decode(takes[1][5], int(takes[1][4]), rate) if len(takes) > 1 else None
        start, o = onset(whole), from_onset(o)
        gain = body(o, rate) / body(whole[start:], rate)
        m = whole[start:] * gain
        model = measure(m, o, rate, listen, work, f"{j + 1:03d}-model")
        model["rest_lines"] = rest_lines(m, o, rate, model["rest"])
        if second is not None:
            t2 = from_onset(second)
            t2 = t2 * body(o, rate) / body(t2, rate)
            yard = measure(t2, o, rate, listen, work, f"{j + 1:03d}-take")
            # The second take read at the model's two pitches: how far the drum differs from itself there.
            yard["rest_lines"] = rest_lines(t2, o, rate, model["rest"])
        else:
            yard = NO_TAKE
        fails, flags = verdict(model, yard)
        flags += raised(build, drum, j if len(layers) == 3 else 2)
        name = f"{label}, {STRENGTHS[j] if len(layers) == 3 else f'layer {layer}'}"
        say(f"\n{name} (layer {layer}): {'FAILS' if fails else 'passes'}")
        for f in fails:
            say(f"  fails:   {f}")
        for f in flags:
            say(f"  flagged: {f}")
        found = None
        if any(d >= 6 for _, d in model["louder"]) or abs(model["strike_db"]) > 3:
            found = sources(parts, j, whole, start, gain, o, model, rate)
            say("  where it comes from, each part alone against the whole model there (0 dB: all of it):")
            for f in said(found):
                say(f"    {f}")
        say("  the listener's top findings (read them):")
        for what, detail in model["top"]:
            say(f"    - {what}: {detail[:140]}")
        hits.append({"j": j, "layer": layer, "label": name, "model": model, "yard": yard, "fails": fails,
                     "flags": flags, "sources": found, "m": m, "o": o, "rate": rate})
    return hits, body_hz


def publish(site, page_tools, drum, label, kit, body_hz, hits, ids, override=None, say=print):
    """The judged hits on the page in `site`, at rows `ids`, and their pictures."""
    state_path = site / "gate.json"
    state = json.loads(state_path.read_text(encoding="utf-8")) if state_path.exists() else {}
    (site / "audio").mkdir(parents=True, exist_ok=True)
    rows = []
    for h, ident in zip(hits, ids):
        m, o, rate = h["m"], h["o"], h["rate"]
        common = 0.89 / max(np.abs(m).max(), np.abs(o).max(), 1e-9)
        write_24(site / "audio" / f"{ident:03d}-model.wav", m * common, rate)
        write_24(site / "audio" / f"{ident:03d}-original.wav", o * common, rate)
        rows.append({"id": ident, "layer": h["layer"], "label": h["label"],
                     "measures": measures_html(h["model"], h["yard"])})
    state[drum] = {"label": label, "kit": kit, "body_hz": body_hz, "hits": rows,
                   **({"override": override} if override else {})}
    state_path.write_text(json.dumps(state, indent=1), encoding="utf-8")
    write_page(site, page_tools, state)
    plot = subprocess.run([sys.executable, str(page_tools / "tools" / "ab_plot.py"), str(site / "mapping.json"),
                           str(site / "pitches.rs"), str(site)] + [str(r["id"]) for r in rows],
                          env={**os.environ, "AB_PLOT_SPAN_S": "10"}, capture_output=True, text=True)
    if plot.returncode:
        say(plot.stderr)
    # A `LOOK:` line a picture: the workspace's hook holds the turn until each is read (the owner,
    # 2026-11-09: pictures a canonical step before anything reaches the owner).
    say(f"\n{drum} is on the page in {site}. Before telling the owner, look at each picture:")
    for r in rows:
        for view in ("onset", "whole", "spectrogram"):
            say("LOOK: " + str((site / "images" / "{:03d}-{}.png".format(r["id"], view)).resolve()))


def page_ids(site, drum, given):
    """The drum's rows on the page: `given` (a,b,c), its rows there already, or the next three."""
    state_path = site / "gate.json"
    state = json.loads(state_path.read_text(encoding="utf-8")) if state_path.exists() else {}
    if given:
        return [int(v) for v in given.split(",")]
    if state.get(drum, {}).get("hits"):
        return [h["id"] for h in state[drum]["hits"]]
    taken = {h["id"] for d in state.values() for h in d["hits"]}
    return [max(taken | {0}) + k for k in (1, 2, 3)]


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("manifest")
    ap.add_argument("drum")
    ap.add_argument("build")
    ap.add_argument("--label", required=True, help="the drum's name on the page")
    ap.add_argument("--kit", default="", help="the kit's name on the page")
    ap.add_argument("--site", required=True, type=Path)
    ap.add_argument("--override", help="put it up although it fails: why (shown on the page)")
    ap.add_argument("--ids", help="its hits' row numbers on the page, a,b,c (a page's notes and approvals "
                    "are kept by row); new rows follow the last by default")
    ap.add_argument("--fit", type=Path, default=FIT)
    ap.add_argument("--listen", type=Path, default=LISTEN)
    ap.add_argument("--page-tools", type=Path, default=PAGE_TOOLS)
    args = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    lower_priority()
    site = args.site.resolve()
    hits, body_hz = judge(args.fit.resolve(), args.listen.resolve(), args.manifest, Path(args.build), args.drum,
                          site / "gate" / args.drum, args.label)
    failed = any(h["fails"] for h in hits)
    if failed and not args.override:
        print(f"\n{args.drum} stays off the page: fix what fails, or put it up with --override \"why\".")
        return 1
    publish(site, args.page_tools, args.drum, args.label, args.kit, body_hz, hits,
            page_ids(site, args.drum, args.ids), args.override if failed else None)
    return 0


if __name__ == "__main__":
    sys.exit(main())
