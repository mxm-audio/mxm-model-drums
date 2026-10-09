# Targeted Wavetable Filtering: synthesizing an acoustic drum

The synthesis behind `mxm-model-drums`' Ringing kick (`crates/mxm-model-drums-dsp/src/synth_kick.rs`),
which the owner named **Targeted Wavetable Filtering (TWF)** (2026-10-08), described as a
technique: what its parts are, the laws they follow, why each is built as it is, and what it
measured. How a drum is taken through it, from a recording to a model a slot plays, is
[`adding-a-drum-model.md`](adding-a-drum-model.md); the history with every number is
`plans/plan-mxm-model-drums-synth-kick.md` (`plans/plan-mxm-model-drums-synth-kick.md` in the private archive).

**Whose ideas.** The two central ideas are the owner's (2026-09-30): the tables — "a waveform/long
sound for the drum, with set overtones. That can then be filtered like a subtractive synth" — and the
animated filter — "an animated parametric filter". The laws, their calibration and the
measurements were worked out with them against the recordings.

**The one rule** is that nothing breaks a patent: what ships is never a recording's per-partial
envelopes (Roland US 11,127,387, claim 1). Within that, how many waveforms, envelopes and filters a
drum takes is whatever works (the owner, 2026-10-09: "There are no rules for how to get it to
work. Just that we should not break the patents. Everything that works is fair game. more
waveforms, mor filters etc.").

## 1. The idea

An acoustic drum's sound is three things:

1. **Groups of overtones that live and die together.** A head's modes are not harmonics, and they do
   not each have a life of their own: they fall into a few groups — the kick's body (its fundamental
   and a partner), its second skin with the strike's short lines, its long low ring — each group
   gliding, rising and dying as one.
2. **A ringing noise whose spectrum moves.** Much of a drum's character is not in lines at all but in
   noise: a broad band that darkens as it rings, and narrow resonances whose centres sink as they die.
3. **A contact.** The beater or stick: a short thump low down and a tick up high, of different
   lengths.

The technique builds each of those with the simplest thing that holds it:

- each **group of overtones** as one **looping wavetable of set overtones**, played like a
  subtractive synthesizer's oscillator — a glide, an envelope, a moving low-pass — so a few numbers
  drive every overtone of the group;
- the **ringing noise** as white noise through a **bank of third-octave bands whose gains follow a
  compact law** of frequency and time — a parametric filter whose curve moves;
- the **contact** as a per-band term of the same law and a short click.

The player turns a handful of controls over the whole; a softer hit is the same patch under
different controls.

**Why not the usual ways.** An oscillator kick (a sine with a pitch envelope) is a drum machine, not
a drum: its spectrum is one line. A physical model is exact about a membrane and costly to run and to
fit. Additive resynthesis, one sine per partial with its own
envelopes read off a recording plus a residual, is close to a recording and is what Roland's
US 11,127,387 claims; it is also hundreds of numbers no player can turn. A sample does not move. The
tables and the animated filter sit between: a few laws, editable, cheap, and — by ear and by the
listener — the drum.

**Related techniques.** A group of partials sharing one envelope, held in one wavetable, is group
additive synthesis (Kleczkowski, *Computer Music Journal*, 1989; Eaglestone and Oates, 1990), and
choosing a few wavetables automatically to match a recorded tone is wavetable matching (Horner,
Beauchamp and Haken, *JAES*, 1993). TWF's own parts beside them: each table's two-stage glide,
linear in hertz; each table's moving low-pass; the noise as a law of third-octave bands with moving
rings and a contact; velocity as a morph of the controls.

## 2. The tables

**Building one.** A table holds up to eight overtones, each a ratio `r` to the table's pitch `f`, a
level and a start phase. Each ratio is rounded to a whole multiple of a common step `s` of the pitch —
1/128 or 1/256 — so overtone `k` sits at harmonic `m_k = round(r_k / s)` of a period whose own
frequency is `f·s`. One period of all of them together is the table: 2¹⁷ samples, built once, played
with linear interpolation. Because every overtone is a whole multiple of the period, the table loops
without a seam, and the overtones' phases meet again every period (the owner: "1/2 + 1/4 = 2/4 +
1/4"). The rounding costs at most half a step of the pitch: at 83 Hz and a step of 1/256, 0.16 Hz,
and the period is 3.1 s — longer than the ring. A step of 1/64 holds the same overtones within about
10 cents in 0.77 s.

**Playing one.** The table plays at `f·s·(1 + d₁·e^(−t/τ₁) + d₂·e^(−t/τ₂))`, so every overtone glides
together:

- the **glide is linear in hertz**, as a membrane's tension relaxes, not exponential in semitones
  (`drum-model-fitting.md` §6: an exponential sweep did not fit);
- **two stages**: a slow drop, and a fast chirp at the instant of highest tension — Virtuosity's hard
  kick sounds its first cycle near 130 Hz for 7.5 ms before settling to 88 Hz;
- its level **rises linearly over an attack** — nothing starts at its peak (§6) — from silence, or
  from a **swell**, a share of where it rises to: a snare's resonant head, driven through the shell's
  air, holds its lines for the first 50 ms; and it falls in **two stages**,
  `(1 − a)·10^(−3t/T₆₀) + a·10^(−3t/T_tail)`: a drum dies fast after the strike and then hangs on;
- it passes a **low-pass whose corner moves** from `c₀` to `c₁` as
  `c(t) = c₁·(c₀/c₁)^(e^(−t/τ))`, with its own resonance: a drum's higher overtones die first. The
  filter is a trapezoidal state-variable filter (mxm-kit's
  [`docs/filters/02-topologies.md`](https://github.com/mxm-audio/mxm-kit/blob/main/docs/filters/02-topologies.md) §2.2).

**Why groups, and what they cost.** Three tables were enough for the kick: body, second skin with
the strike's lines, long ring. The first tuned set read 51 established differences against the
hard layer's takes where an engine fitted line by line to one take read 30, and the owner called it
"almost perfect"; tuned further, 36 (the takes against each other: 3–12). What a group gives up is
measured: one envelope for the group cannot give two neighbours different lives (about 20
differences on the kick), and every overtone starting at phase 0 adds up to one sharp first swing
(about 10). Spread the phases; split a group when the listener shows two lives in it. The voice
holds four tables: built from their recordings, the kick and both of Virtuosity's snares started
closer in four than in three, and their presets (the hard layers) ended there 4–8 differences closer
on two of the three.

**Why set, not measured.** Each overtone's ratio, level and phase is a number a person sets — and may
edit — not a curve followed through a recording. That is what keeps the patch a patch of laws.

## 3. The animated filter

**The bank.** Third-octave bands from 20 Hz up to 20 kHz (or 0.45 of the rate), about thirty. Each
band is two band-passes in cascade at Q 2.78, which meet at −3 dB a sixth of an octave either side of
the centre. Two things matter more than they look:

- **each band has its own white noise.** Bands filtering one noise cancel where they overlap — 12 dB
  low and notched on the kick;
- **each band's gain is calibrated with every band playing**, read the way the analysis reads a band
  (through its own filter): a band calibrated alone misses its neighbours' leakage by 1.5 dB. A test
  holds the bank to its law within 1 dB.

**The law.** Each band's level, in dB of its RMS, is the power sum of four kinds of term, with
`x = log₂(f/500 Hz)` and `t` the time since the strike:

- a **broad band**: `L + slope·x + curve·x² + rise(t) + stages(t) + tilt·x·(1 − e^(−t/τ))` — a
  spectrum at the strike, a rise, two stages, and a tilt that darkens it as it rings;
- the **contact**: per band, a level and a T60, `L_k + rise(t) − 60·t/T₆₀,k` — the strike's thump
  and tick, whose lengths differ by band (Virtuosity: 25–50 Hz holds to 35 ms, above 5 kHz it is over
  in 2);
- up to four **rings**: `L + shape + rise(t) + stages(t)`, a resonance of width `q`,
  `shape = −10·log₁₀(1 + q²(ρ − 1/ρ)²)` with `ρ = f/centre(t)`, whose centre moves
  `centre(t) = c₁·(c₀/c₁)^(e^(−t/τ))` — a ring sinks as it dies (the kick's, 580 → 450 Hz);
- a snare's **wires**: a broad band of their own, its time counted from their first return, silent
  before it (below).

`rise(t)` is a linear rise in amplitude, `20·log₁₀(t/t_rise)` until it arrives; `stages(t)` is the
two-stage fall above.

**Why a law.** On the kick, a law of 32 numbers came closer to what the lines left than the same
bands' measured curves did — 390 numbers (45 audible differences against another hit, 49 for the
curves). The contact is a term of its own because fitted together with the rings, the rings were
spent on the strike: +33 dB bursts dying in 3 ms instead of the drum's ring.

**The wires.** A snare's wires leave the snare-side head at the strike and slap it when they come
back; the head radiates the slaps. So the buzz is the skin's noise, caused by the wires (the owner
asked, 2026-10-08), and it comes late: on Virtuosity's snare, wires on against off at matched
layers, 20–39 dB more above 4 kHz from 10 ms after a soft strike and 13–15 ms after a hard one,
falling twice as fast after the soft one. It does not pulse with the head's cycle (its level folded
over the cycle varies about 2 dB, as without wires), so a law carries it: no follower of the tables,
nothing more a sample than the bands it keeps sounding. Its controls at the softest strike are its
own — level, fall and return (§6).

**Playing it.** The gains are worked out from the law every 32 samples through the strike's first
50 ms and every 256 after, eased in a line between; a band 100 dB below the strike's loudest band is
not run. Relative to the strike, not to full scale: a soft hit's quiet bands are still heard once it
is brought up to level.

## 4. The click

White noise through a band-pass, falling with its own T60: the beater's tick. A short thing, and
where the kick's attack got its edge back.

## 5. The controls a player turns

`Controls` (`synth_kick.rs`) is the handful: tune; each table's level and decays (the three
waveforms' mix — body, skin, ring); the glide's depth and time; attack (the tables' rise and the
contact's level); click; the filter's level and decays; tone (the tables' corners and the filter's
tilt). Each is neutral at the patch and mapped onto the settings by `Controls::apply`, a pure
function, so it can run at every strike. In the plugin they are a slot's general controls, and
their **ranges reach far past the drum** (the owner: "It is a creative tool, so range should extend
way past real drums. Like resonance does on filters and have created whole musical genres"): times
from an eighth to eight times, levels from off to +12 dB, two octaves of tune.

## 6. Velocity as a morph

A softer stroke is not only quieter: it is lower, darker, with less beater and a different ring. The
patch holds the **controls at the softest strike**, and a strike at velocity `v` plays the patch under
controls a share `1 − v` of the way toward them (levels and semitones in a line, times
geometrically), its level following `v`. The hardest strike is the patch exactly. On the kick,
the softest strike's tune read from the layers' rest pitches and the other controls fitted to the
soft and middle layers with the hard one held: 79 → 69 and 65 → 54 established differences. Fitted
too, the tune took the soft kick two semitones down for a lower count (52, 53), which the owner
heard as not following the recording; they chose the kick at the recording's pitch (2026-10-09:
"No change in pitch with velocity").
The plugin's Velocity control scales how far the morph reaches, from level alone to four times.

**A middle strike** (`Middle`, off by default) bends that line: the patch may hold the controls at a
middle velocity too, and a strike above it sits between the patch and them, one below between them
and the softest's. Set to the line's own controls it plays as off, but for rounding. A pillowed kick
needs it: Big Rusty's damped kick falls 20 dB in 24–26 ms at a medium strike, as at a hard one
(24–36 ms), and only its soft strike rings longer (52–56 ms), as a pillow a soft beater barely
presses into would; no line from the hard strike to the soft one gives that.

## 7. What it costs

At 48 kHz in release: one voice about 1.0 % of one core, most of it the animated filter (2.3 % before
the law was worked out less often late in the ring and silent bands skipped, with the same counts on
every layer); sixteen kicks struck together 18 %. A snare's wires add 0.08 % to a voice (1.08 %). The tables are built once per model — about
24 ms — and shared by every voice.

## 8. How close it came

Virtuosity's hard kick, the listener counting established differences against the layer's takes: 36,
where the takes differ from each other by 3–12; the soft and middle layers through the morph, 69
and 54, at the recording's pitch. The owner, on the
tables: "It is almost perfect". Open still: the first swing of the strike a little large and its
cycles about 3 ms late, and the late decay a little long, which the Decay control covers.

## 9. Beyond the kick

Nothing in the parts is a kick's: a snare's heads are tables, its wires a late band of the filter's
(§3), its stick a contact and a click. For drums whose noise is most of the sound there is **new
noise on every hit** (`fresh_noise`): each strike after a voice's first moves the seed on, so a
roll's hits are not one noise again and again; the kick keeps it off and replays one. **A fourth
table**, for a drum whose lines live four ways (§2). And **a middle strike** (§6), for a drum whose
medium hit is not between its hard and soft ones.

## 10. Where it lives

| Part | Code |
|---|---|
| The voice: tables, animated filter, click, controls, velocity morph | `crates/mxm-model-drums-dsp/src/synth_kick.rs` |
| The kick's patch and its controls in the plugin | `crates/mxm-model-drums-dsp/src/ringing_kick.rs` |
| Reading a drum, tuning, exporting a patch | `crates/mxm-model-drums-dsp/examples/model_drums_kick_synth_fit.rs` |
| The voice's laws on synthetic signals | `crates/mxm-model-drums-dsp/tests/synth_kick.rs` |
| Cost | `examples/model_drums_synth_kick_cost.rs`, `examples/model_drums_engine_cost.rs` |
