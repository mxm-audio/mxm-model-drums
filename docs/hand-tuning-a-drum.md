# Hand-tuning a drum

How a drum's sound is tuned by hand against its recording, with `tools/drum_hand.py`, and what that
found on Big Rusty's kick and snare (2026-10-14). The build drafts a patch and
[`drum_gate.py`](../crates/mxm-model-drums-dsp/tools/drum_gate.py) checks it for gross faults; the
strike, the body and the balance are tuned here, one change at a time (the owner, 2026-10-13:
"Perhaps the automated way is the wrong way to go?", agreed). A howto, not a contract: the
contracts are the DSP crate's [`AGENTS.md`](../crates/mxm-model-drums-dsp/AGENTS.md), the reasoning
behind them its [`NOTES.md`](../crates/mxm-model-drums-dsp/NOTES.md#fine-tuning-a-drum-in-full), and
the build this starts from is [`modelling-a-cymbal.md`](modelling-a-cymbal.md)'s route.

## What it taught

Big Rusty's kick and snare were tuned this way on 2026-10-14, and the owner approved every hit of the
kit on 2026-10-16 ("you did a very good job", "im happy"), after one note more: the soft snare's
tail. The automatic build had taken two pages of the same drums without one approval. What made the
difference, in the order it matters:

1. **The owner hears shapes in time; band levels hide them.** "Lacks punch", "something in the low
   end", "a carboard box in the beginnig", "the attack is softer... a low frequency thing" were each
   about the first 10–40 ms: a glide, a swing's size and timing, a click 4 ms late or 4 ms early.
   "A very long tail" was about texture: lines where the take has a wash, at the same level. Read the
   waveform, the half cycles, the click and the late texture before any band map.
2. **The model is a sum, and parts read right alone go wrong together.** Two parts on one
   frequency cancel by their phases; the page's loudness match moves every part when one grows; a
   reading's window leaks one part into another's band. After any change, read every band and every
   layer.
3. **The drum's physics names the fix.** A tension glide down to the drum's mode is the punch; the
   felt beater's force peaks 3.5–4.5 ms in and the stick's 1.5–2 ms in, so the click is there and
   not at 0 ms; a buried beater stops the hard hit's ring; one mode of the drum is one part of the
   model. Each fix that held was one of these, each guess that did not was dropped.
4. **A measure is checked against a picture before it is trusted.** The gate's click reading had
   passed a kick 13–14 dB too bright; the listener read a strong 31 Hz line as a 66 Hz mode; a band
   map read the late wash as ring. Each was found by looking at the waveform and then reading the
   measure's own code.
5. **One change at a time, kept or dropped on the reading, written down when found.** The kick took
   21 versions in an afternoon, each a named edit of the last (`target/hand/<date>/`); the owner
   asked for the methods and findings written down as they come (2026-10-14), and this guide is
   that record.

## The loop

1. **Start from the version the owner heard and noted.** Copy its build with no edits:
   `drum_hand.py patch <build> <dir>/v0 <drum>`. Every later version is a `patch` of the one before,
   so each step is one set of named edits, and any version can be rebuilt from its parent.
   Keep the versions that reach the page, and each one's edits and reason, under
   `target/hand/<date>/` (local, like every build): a session's scratch folder does not last.
2. **Read the note through mxm-drum-machine's `docs/drum-model-fitting.md` §7** and pick the
   reading that would show it. A note about the attack, punch or "something in the low end" is read
   in the time domain first (`waves`, `halves`), not in band levels: a band map cannot part a 50 Hz
   band in a 10 ms window.
3. **One change, then read every layer.** Soft, middle and hard each against its own take. Keep the
   change if the reading moved the right way on every layer and nothing else moved the wrong way
   (`bands` shows everything else); otherwise drop it and try the next idea. Say what changed and why
   in the version's edits, not afterwards.
4. **Look at the pictures** `waves` draws, not only the numbers: the first cycles of a strike are
   shapes (a push, a sharp rise, a held swing), and a number per window hides them.
5. **The gate, then the page.** `drum_gate.py` with the drum's page ids and `--site` a test site;
   publish from there. Where a choice is taste rather than measurement, put two or three versions
   side by side (the snare's A and B differ only in its ring's length).

Everything runs at below-normal priority, one render at a time (the owner, 2026-10-11: "stop running
so much in parallel, my machine is unusable"). A render takes about 20 s.

## The readings

`drum_hand.py <command> <drum> <build>` renders the build's layers through the fit's `page` mode
into `<build>/_render`, cuts model and take at their onsets and matches the model to the take in
body loudness, as the gate does. `--fit` (or `$MXM_DRUMS_FIT`) is the fit's executable;
`--manifest` (or `$MXM_DRUMS_MANIFEST`) its local manifest, never committed.

| Command | Shows | Use it for |
|---|---|---|
| `waves --ms 40 --cut 200` | the waveforms overlaid, whole and low-passed | the strike's shape, the thump's timing and size, a push before the rise |
| `halves --cut 150` | each half cycle of the low end: when it starts, its rate, its peak; the low spectrum's peaks at 20–60, 60–160, 160–400 and 400–1000 ms | a pitch glide, a late or early thump, which low lines ring when |
| `mode --hz 31 --width 6` | one low mode's envelope against the take's peak, 20 ms to 2 s | a ring's decay, two parts cancelling on one frequency |
| `click` | the energy above 2 kHz per 0.5 ms over 12 ms | where the click sits, a tick where the take has none |
| `bands` | each metal band, model minus take, eight windows to 1.28 s; the hiss, strike and body-gain line | the balance after any change; recording hiss |
| `tail --layer 1` | each band from 0.3 s to the end, model and take, against the take's floor in its last second | a ring that goes on where the take's is a wash |
| `rest <build>... --layer 3` | the listener's rest pitch and strongest mode, 160–400 ms | why the gate says "rings at X Hz" |

## The levers in a patch

- **Tables** (`tN_*` in `fit-named.tsv`): a period of up to eight overtones (`tNoK_ratio`, `_db` at
  most 0, `_phase` in radians, a sine), its level, a two-stage envelope (`tN_s` the first T60,
  `tN_tail` the share falling with `tN_tail_s`), a linear attack (`tN_attack_ms`), a low-pass
  sweep, and a glide `f = hz·(1 + drop·e^(−t/drop_ms) + drop2·e^(−t/drop2_ms))` (`tN_drop` at most
  0.5, `tN_drop2` at most 4). The fit clamps every setting to its range without a word: a
  `t4_drop` of 2.94 played as 0.5.
- **Each softer reading's tables** (`metal.tsv`): `softer_table` a level and a factor on both T60s
  (`stable`, `sdecay`), `softer_line` each overtone's level (`sline`). A reading cannot give a
  table a different envelope shape, only a scaled one.
- **The strength controls** `vs_*` (soft) and `vm_*` (middle): `pitch_depth` scales every table's
  glide depths, `pitch_time` their times.
- **The metal**: fourteen bands, each a level curve over ten points at 0, 2, 7, 20, 60, 170, 500,
  1500, 4000 and 8000 ms, straight in dB between them, times the band's `stretch` (a stretch of 2
  puts the second point at 4 ms; `drum_hand.py stretch` moves the points and keeps the curve). Each
  reading has its own curves (`band:SLOT:B:K`). A band's exact lines take random phases from the
  seed. The tick (`tick:SLOT`) is a Gaussian spike at the strike.
- **Partials** (`pK_*`): sines at a ratio of `body_hz`, each with its own level (at most 0 dB),
  T60, tail, attack and start phase, scaled by velocity: a short coherent thump at a set phase,
  where the tables are taken. The body oscillator's phase only runs 0–π/2 and its pitch to 120 Hz.

## What to watch for

- **The page matches loudness, so one part moves all the others.** The page's renders are scaled to
  the take's body loudness, the mean power of the loud 5 ms windows of the first second. Lengthen
  the kick's thump and its metal and other tables read 10–15 dB low in every band; raise the
  snare's soft thump 3 dB and its other bands read 4 dB low. After any change to a loud part, read
  `bands` for the rest.
- **Two parts on one frequency add or cancel by their phases.** The kick's thump landed on 31.0 Hz
  where the metal's exact line rang 30.88 Hz, nearly in antiphase: its 31 Hz ring through 30–150 ms
  came out 6–8 dB weak, and silencing the metal's lowest band brought it back. A metal line's phase
  is random, so one mode is played by one part, or by two whose phases are set: a table overtone's
  phase is a setting.
- **A glide moves a sine's phase.** Gliding `f = hz·(1 + d·e^(−t/τ))`, a sine ends `2π·hz·d·τ` ahead
  of a steady one at its rest pitch. Two parts set in phase stay so on every strength while `d·τ`
  is the same (`pitch_depth × pitch_time` = 1 for the softer readings).
- **The tick is not a drum's click.** A tick fires at 0 ms; Big Rusty's kick's felt beater clicks
  3.5–4.5 ms in, the snare's stick 1.5–2 ms in, and neither take has anything at 0 ms. Silence the
  tick and let the bands' 2 ms point (or 4 ms, stretched) make the click.
- **Read a click high-passed.** The bare first 3 ms, transformed, spread a thump over the highs
  (the window's edges): the kick the owner heard as "a carboard box in the beginnig" clicked 13–14
  dB over its take and read within 2 dB, and a snare 3.5–7 dB over read 1–4 dB dull. The gate now
  high-passes first (`STRIKE_HZ`, `STRIKE_S`); the build's strike steps still read the old way.
- **A late wash read as a ring.** A band's curve is read from the take's power, and late in the
  ring that power can be noise (the snare's wires, the room, the recording) where the model plays
  it as its band's lines: the same level, heard as a long tonal tail (the owner on the soft snare,
  2026-10-16: "a very long tail that is not in the original... You ar not mistaking the noiise for
  a very long decayl?"). Compare texture, not only level: a band's peak over its median, from 1 s
  on, was 7–12 dB in the take and 14–19 in the model at 179–2277 Hz. Render the metal and the
  tables apart (`patch ... nometal`, or the tables' levels to −200) to see which part rings on.
- **The recording's hiss** stands in the late high bands as a floor the take never drops under:
  their late points (500 ms on) come down or go silent until `bands`' hiss reads well under 0.
- **Onsets.** The gate's onset is the first sample within 40 dB of the peak. A take's can be a quiet
  push ahead of the thump, so compare the half cycles' times, not only the first swing's.
- **The rest pitch is the listener's rule**: the lowest believed mode within 12 dB of the strongest,
  160–400 ms. Its modes start above the kick's 31 Hz, and it can read a strong 31 Hz line's skirt
  as a mode of its own (at 43 or 66 Hz on the kick): `rest` says which, and a line under its range
  that stands over its take's is the first suspect.

## Big Rusty's kick, 2026-10-14

The owner's notes on the version built 2026-10-13: the soft hit hissed; the middle "lacks
'punch'... something in the low end... Perhpas some phase stuff"; the hard "carboard box in the
beginnig. Too much middle tone. Also lacks punch".

- **The thump.** The take's low end is one tone falling from about 120 Hz to 31 Hz in 35 ms: its
  half cycles under 150 Hz run 60, 42, 33, 30 Hz on the soft hit and 69, 48, 41 Hz on the hard.
  The model's strike table rang a fixed 48 Hz with a 137 Hz overtone and a 35 ms T60: one sharp
  cycle 3.5 ms early, then noise at 170 Hz (the cardboard). The soft and middle readings had also
  cut its 48 Hz 11 and 5 dB, leaving the 137 Hz on top. Remade as one sine at 31 Hz (phase π, a
  dip first) gliding with `drop2` 2.94 over 9 ms, 3.5 ms attack: the soft hit's half cycles now run
  61, 45, 35 Hz, each 1–2 ms ahead of the take's. On the hard hit the take's second and third, 48
  and 41 Hz, run slower than the model's 43 and 34.
- **Its decay by strength.** The hard take's ring stops after two and a half swings (the head
  meeting the buried beater); the soft and middle ring on. T60 0.15 s on the hard hit, 0.45 and
  0.65 s on the middle and soft (`sdecay`).
- **The long 31 Hz ring** decays at about 3.5 s, and the hard hit's sits 12 dB lower against its
  thump than the soft's. A table's per-strength factor scales both its stages, so the thump table
  could not carry it (the best fit gave the soft hit a 25 s ring). It moved to table 1 as a sixth
  overtone at 30.91 Hz (281/480 of its 52.8 Hz), in phase with the thump after its glide, 25 ms
  attack, and the metal's lowest band went silent. The 31 Hz envelope now holds within 2–4 dB of the
  take's to 2 s on the soft and middle hits.
- **Balance and hiss.** The metal and the other tables came up 10 dB against the longer thump. The
  bands from 1.1 kHz lost their points from 500 ms (hiss: +3 to +5 dB over the take's floor, now
  47–60 dB under).
- **The click.** The tick fired at 0 ms, 13–14 dB over the take's click on the middle and hard hits.
  Tick off; the bands from 1.8 kHz stretched ×2 so their second point sits at the beater's 4 ms.
- **The middle hit's rest pitch.** Once the 31 Hz ring no longer cancelled, the listener read a mode
  the take does not have as the middle hit's strongest at 160–400 ms, and the gate failed it
  ("rings at 66 Hz where the take rests at 71 Hz"): 42.9 Hz with only the metal's lowest band
  silenced, 65.8 Hz with the ring in table 1, neither in a spectrum of the window. The listener's
  modes start above 31 Hz; it reads a strong 31 Hz line's skirt as one of its own. The middle hit's
  ring stood 1.5–3 dB over its take's at 100–200 ms: down 4 dB, its thump 2, the hit rests at the
  take's 71.3 Hz and the kick passes the gate.
- **Open.** The hard hit's 689–1107 Hz rings 6–8 dB over at 10–20 ms, from neither the bands nor the
  tables alone; its first push, at 2.5 ms, dips deeper than the take's.

## Big Rusty's snare, 2026-10-14

The owner on version A, tuned by hand on 2026-10-13: "soft, moddle and hard are all very close now.
But the attack is still somewhat softer than the original. It must be a low frequency thing
because o can more feel it in my ears when using my headphones than I can say concretely what it
is."

- **The first low cycle.** Under 200 Hz, the take's first upward swing at 4–5 ms was twice the
  model's on every strength (5–7 dB), its first cycles at 120–130 Hz before the head's 153 Hz
  takes over; from 15 ms on they matched. A partial at 125 Hz (`p1`, 1.04 × `body_hz`), start
  phase −1.96 rad (a dip at 0.5 ms, the peak at 4.5 ms), 1.5 ms attack, 40 ms T60, −14 dB: the
  soft, middle and hard swings now stand at 70, 86 and 78 % of the take's, on time.
- **The rumble.** The take holds a 35–47 Hz rumble 150–200 ms on the soft and middle hits; the
  model's 41 Hz table rang 0.125 s from its first sample at full level, and on the soft hit, 20 dB
  up, bent the first cycle 2.5 ms late. Now a 40 ms attack and 0.6 s T60, 8, 14 and 20 dB down on
  the hard, middle and soft hits.
- **The soft hit's low bands** (76–179 Hz, their first 7 ms) stood 10–15 dB over the hard's against
  their tables; their random-phase noise smeared the soft first cycle. Down 10 and 6 dB there.
- **The click.** The tick fired at 0 ms, where the take is silent (−19 dB), 3.5–7 dB over the take's
  click in all; the stick's click peaks at 1.5–2 ms. Tick off, the bands from 1.5 kHz 10 dB lower at
  0 ms and 2–4 dB higher at 2 ms. The gate's high-passed click now reads +4, 0 and +1 dB against the
  take's on the soft, middle and hard hits.
- **The attack's peak.** Whole, the take pushes in for about 2 ms, then rises sharply to its largest
  peak at 3 ms; the model peaked at 5.8 ms, where its strike table's overtones happened to add.
  Each overtone's start phase set to `π/2 − 2π·f·3 ms` (`tNoK_phase`; `f` the overtone's rounded
  frequency, `round(ratio·den)/den·hz`) puts them all on one peak at 3 ms. Set on every overtone, the
  153 Hz too, the low ring after 10 ms then fell against the thump; set on the 191, 269 and 470 Hz
  and 1.16 kHz only, the peak sits at 3–3.5 ms on every strength (the hard hit's at 0.25 against the
  take's 0.34) and the hard hit's first low swing drops from 78 to 52 % of the take's. Raising the
  thump 3 dB to make that back put every other band of the middle and hard hits 3–12 dB under (the
  page's loudness match). Lined up, the soft hit's click read 6 dB over its take's, and its bands
  from 1.5 kHz came down 4 dB at 2 ms. Version B is that version; A keeps the late peak and the full
  low swing.
- **The soft hit's tail** (2026-10-16; everything else approved): the owner heard "a very long tail
  that is not in the original". By level the model's late bands sat with the take's, or under; by
  texture the take's late 179–2277 Hz is a wash (peak over median 7–12 dB) and the model's are
  lines (14–19 dB), and all of it came from the metal, the tables 5–60 dB under from 0.6 s. The
  soft reading's bands to 2.3 kHz: −3 dB at 170 ms, −10 at 500 ms, silent from 1.5 s; the ring
  to 320 ms holds within 5 dB and from 0.64 s the model is 20–45 dB under the take's wash. In A
  and B alike, which share it.
