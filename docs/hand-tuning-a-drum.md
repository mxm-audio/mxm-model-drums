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
   21 versions in an afternoon, each a named edit of the last (`target/hand/<drum>/`); the owner
   asked for the methods and findings written down as they come (2026-10-14), and this guide is
   that record.

## What the build now does by itself (2026-10-22)

The levels this guide moved over and over are solved by the build's twf-resolver (`build --solve
yes`, `drum_kit.py`'s default; `examples/twf_build/solve.rs`), on the patch's parts rendered alone
against each layer's take, from the levels as read (no trial renders before it): lines raised to
fill "lacks" come down to +6 dB at most, a softer reading's table line never stands over its
table's strongest, the strike's cells weigh double, lines may not stand
over the take's at their pitch, the curves follow the take where it rings and never rise after
0.5 s, and the take's hiss (read from its end: Big Rusty's is the 16-bit export's dither; or the
recording's noise where the drum sounds, if more: the takes fade out, and their ends hold the dither
alone) is taken out before the two are compared: where the take is down to it, the model stands 10 dB under it and
falls on as the drum fell before; lines stand at most 3 dB over the take's, and a level may come
down 80 dB; it compares at one level, the median over the take's loudest cells of take less
model, read at the start and held, and leaves the strike's first 5 ms to the tick, judged there
octave by octave; a cell is right anywhere between the two takes (bleed only adds), and only its
excess counts where the quieter take is down to its hiss. Its `edits.txt` names each change in this
guide's words, so a hand starts from it. The owner on six drums solved so: "It has improved
immensely". The gate reads the strike's lines both ways (the bells), a take's sustain and raised
lines; `tools/drum_cells.py notes` reads the notes below as checks (`tools/drum_notes.tsv`).

Still the hand's: the strike's shape (waveforms, half cycles, a click's timing), glides and phases,
a sizzle's rattle (`rattle:`, fitted by simulation), and everything that is taste.

## The loop

1. **Start from the version the owner heard and noted.** Copy its build with no edits:
   `drum_hand.py patch <build> <drum>/v<next> <drum> --why "..."` from `target/hand/`. Every later version is a `patch` of the one before,
   so each step is one set of named edits, and any version can be rebuilt from its parent.
   **A folder per drum** (the owner, 2026-10-23: "restructure it per drum"): its versions in
   `target/hand/<drum>/v1`, `v2`, … numbered in the order made, its log `log.md` and its readings
   (`readings/<day>/`) beside them, local like every build; a session's scratch folder does not last.
   What a day's work shared, its fit, manifest, test site and scripts, is in `target/hand/days/<day>/`;
   `target/hand/moved.tsv` gives each version's place before, under the day it was made, which the
   jobs in `queue/done/` and the notes below still name. A round's renders are one job in
   `target/hand/jobs/`, run directly at low priority, one at a time (the owner, 2026-10-25: "dont use
   the queue"; the command in `crates/mxm-model-drums-dsp/AGENTS.md`).
   **Every step tried on a drum goes in its log** (the owner, 2026-10-23: "do you keep a detailed log
   of the steps you try? Fore each drum?"). `patch` and `stretch` take `--why "<reason>"` and write
   the version's parent, edits and reason to its `version.txt` and as an entry in the drum's
   `log.md`; under each entry go what the version read (gate and screen per strength)
   and whether it was kept or dropped, and the tries on a render that made no version (`try_rest.py`,
   `swap_band.py`, an envelope), with what they showed. Big Red's held snares'
   logs (`target/hand/rsnctside/log.md`, `rsntamb`, `rsntambrim`, `rsnsc`) show the form.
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
   publish from there. A rebuild of a sound the owner marked takes his rows (`--ids`), never new
   ones beside the old (the crash chokes, 2026-10-18). Where a choice is taste rather than measurement, put two or three versions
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
  reading has its own curves (`band:SLOT:B:K`); `late:SLOT:B=RATE` sets a band's points past 500 ms
  falling at a rate. A band's exact lines (`exact` rows, `softer_exact` for the softer readings:
  frequency, level, trim) take random phases from the seed. A band's table, its lines and noise
  floor, is scaled to unit power before its trims are added: a line's level (`exact:SLOT:K`) is its
  share of the band, so lowering one raises the band's other lines, while a trim (`trim:SLOT:K`)
  moves that line alone. `exactmove:SLOT:K` moves a line. The tick (`tick:SLOT`) is a Gaussian
  spike at the strike.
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
  that stands over its take's is the first suspect. Its modes are decaying ones only, read per
  half-octave band: lines 1–3 Hz apart that beat, or a line in its band's noise, go unfound, and a
  line found at +12 dB was not at +10. A wrong rest is more often another line ringing over the
  take's in 160–400 ms than the take's own line missing: read both sides' modes (`modes.sh`) and
  each suspect's envelope (`line_env.py`), and try the fix on the render (`try_rest.py`) before a
  rebuild (the sidestick, below).
- **The gate holds the listener's rest to its lines** (the owner, 2026-10-24). Where the listener
  reads the model's rest more than 3 % off the take's, the hit fails only where the take's line
  stands 6 dB under the take's in the model (a line within 2 % of its pitch counts) or the model's
  own line 6 dB over the take's there, each in a narrow band over 160–400 ms and past the two takes'
  own (`drum_gate.rest_lines`); otherwise the gate flags the reading with both lines' levels. A rest
  failure is then a line to move by the dB it names, not a reading to chase.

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

## Big Rusty's snare articulations, 2026-10-16

The rimshot, rim click, sidestick and edge, after the owner: "you can use the already approved drums
as a basis. They will probably have some shared tonality". Each was gated twice, from the approved
Snare 14 A and B and from its own build (`drum_kit.py`), then tuned from the closer start. Versions
and edits in each drum's folder (`target/hand/rsnrim/`, `rsnrc`, `rsnside`, `rsnedge`), the day's
scripts in `target/hand/days/2026-10-16-artic/`.

- **Where the approved snare fits.** For the edge, the approved A's hard hit passed against the
  edge's takes as it stood, its softer hits only the snare's body lines 11 dB high. For the rim
  strokes it did not: their attacks are 13–32 dB brighter than the snare's and its body lines
  10–20 dB louder than theirs. A stroke that strikes the head shares the drum; one that strikes
  the rim shares little but the shell. The edge's own build passed too, once its soft attack was up.
- **"Strikes dull" is the bands, not the tick.** The gate's strike highs are the energy above 2 kHz
  in the first 5 ms; in these patches that is the metal bands' first two points (0 and 2 ms) from
  2.3 kHz up (`band:SLOT:9…13:0` and `:1`). A tick 7 dB louder moved it 0.6 dB; the bands moved it
  the 6–7 dB needed.
- **The rim rings past the build's curves.** Each build's band curves fall silent from 1.5 s, and
  most of them fall 20–60 dB/s from 170 ms; the rim click's and rimshot's takes ring on 7–25 dB
  over their floor at 0.6–1.2 s (`tail`). Raising a silent point by a few tens of dB leaves it
  silent: `late:SLOT:B=RATE` sets the 1.5, 4 and 8 s points from the 500 ms one at the take's rate.
  The rate is the take's own, per band, from `tail`'s two windows: 12–24 dB/s to 400 Hz,
  36–44 dB/s around 1–2 kHz on the rimshot; one rate for every band left the upper ones 5–10 dB
  long. The rim click's 3.5–5.3 kHz band (its 4.3 kHz rim line) also fell silent between 170 and
  500 ms: its 500 ms point set 8 dB under the 170 ms one, then trimmed 27 dB, since the band's
  strong line rides on it.
- **A rest pitch is lines, and a reading may lack one.** The rim click's take rests on its rim's
  838 Hz line; the hard reading had it weak beside 694 and 764–770 Hz, the middle reading not at
  all. `exact:` raised and lowered lines, `exactmove:` moved a weak line of the middle reading to
  838 Hz. Each change read with `rest` before the gate.
- **Lifting a band lifts its lines.** The rimshot's 76–117 Hz band read 20 dB short against its take;
  raised 20 dB, its two lines stood 14–20 dB over the take's. The take's energy there is broadband,
  the model's in a few lines: read the lines (`rest`, the gate's line list) before lifting a band.
- **A quiet take's rest pitch is fragile.** The soft rimshot's take (its hiss 28 dB down) reads as
  resting at 1019 Hz; its spectrum over the same 160–400 ms has no 1019 Hz among its strongest
  lines, and the model's matches it there. Four versions chased the reading before the spectra were
  compared; compare them first.
- **A build can come out upside down.** The edge's hard hit swung down at 3 ms where its take swings
  up; set to peak at 3 ms (`π/2 − 2π·f·t`), the 139 Hz overtone that seemed to make the swing moved
  nothing. Read upside down, the model's 0.5 ms spike, 3 ms swing and 6.5 ms dip all sat on the
  take's, on every layer: the whole model, not a part, was inverted, and a lone sound's absolute
  polarity is next to inaudible. Before chasing a part's phase, compare the low-passed waves with
  the model inverted (`waves`).
- **The cymbals' "hiss" was mostly the takes' ring.** The ride edges and the hi-hat's foot splash
  failed "rings the recording's hiss", but `tail` showed each take ringing 15–36 dB over its last
  level to the end of its file (the sizzle ride's rivets in every band to 19 kHz): the gate's floor
  is then the ring, and a model that rings like its take cannot stand 10 dB under it. Cut to pass,
  the Ride 22 edge's 1.5–3.5 kHz fell 9–34 dB under its take from 2.4 s; trimmed only at 8 s, it
  matched the take and still failed. The models went up matching their takes, the page saying why.
  Read `tail` before shortening: shorten where the take is down to hiss, not where it rings. The
  gate now reads the hiss band by band (2–4, 4–8, 8–16 kHz), each where the take's own band has sat
  at its floor for over a second: read as one 2–16 kHz band, the crash choke's takes were "down" at
  1 s by their highs while their 2–3.5 kHz rang to 2.4 s, and a model ringing with them failed.
  Each window's level is its bins' power over the window's sum of squares (the owner, 2026-10-24):
  read as the bins' power alone, a 200 ms window stood 4.2 dB under the 0.5 s floor of the same
  noise, so a take was "down" while still about 7 dB over its floor.
  The take's floor is its own file's end, the model read while it sounds: the long cymbals' models
  render 10 s where their takes run 17-21 s, and at 10 s the sizzle ride mallet's take still rang
  20-23 dB over its hiss.
- **The approved cymbals were further than the builds** for the hi-hat's openings and splash and the
  ride edges: 13–21 of the takes' lines missing, low lines 10–40 dB over, the strike 11–22 dB too
  bright. Openness and the edge change the cymbal's whole ring, not one part of it.
- **A rest pitch below the strongest: lift the strongest.** The half-open's soft hit rests on its
  take's 1308 Hz line, its strongest; the model's own strongest was there too, but a 535 Hz overtone
  within 12 dB was "lowest", and lowering it promoted 360, then 922 Hz. Its table lifted 6 dB instead,
  the rest held at 1308 Hz. Giving the ride edge's soft reading the middle reading's lines (a
  cymbal's modes do not move with the strength) left its missing-lines count where it was.
- **The owner's first notes** (2026-10-16): the sidestick approved; the rimshot "very close", its
  "body too deep in pitch": its thump read 130–153 Hz in its first 60 ms where the take's reads
  164–172 Hz (`halves`), a 155 Hz table and metal lines at 111–132 Hz carrying 11–36 dB trims; the
  table to 170 Hz, the lines down 12–22 dB, and the thump sat at 166–172 Hz. The foot chick "sounds
  more like a snare drum", "has the body of a snare": two cymbals clapping have no drum in them, and
  its build had given it a 41 Hz table with a 277 Hz overtone and a 0.1 s ring; without it, it
  passes as before. The chokes "soft and generic washy" against "much more metallic" takes (the crash
  and the sizzle crash): a free cymbal's patch under a grab keeps the free ring's wash; built from
  their own takes instead. The china's choke struck hard was approved as it stood.
- **A mallet is the drum's lowest mode.** Every mallet's build clicked like a stick (7–27 dB over
  its take's strike), the bands and the tick both: `band:SLOT:9…13:0/1` and `tick:SLOT` by the
  excess. On the Tom 18, the take's mallet strike rings its 57 Hz mode and little else, where the
  approved tom's stick strike rings its 100–200 Hz modes 13–31 dB louder. Lowering the model's
  100–300 Hz lines' levels one at a time only raised the next ones (a level is a share of its
  band, which keeps its power: lower them by their trims); raising its 58 Hz table 10 dB put the
  middle hit's lines right in one step.
- **A choke is built from its own takes** where its patch from the free cymbal is too washy: the
  takes are one strength, so its soft and middle layers are the same takes 16 and 8 dB down (local,
  `target/hand/days/2026-10-16-chokes/`), and velocity moves its level, not its tone.

## The owner's second notes on the articulations, 2026-10-17

The owner's notes of the night before, one or two strengths of a sound each, worked the next
morning (versions in each drum's folder, made under `target/hand/days/2026-10-16-*`). What held:

- **Change only the strengths with a note.** Each reading has its own band curves, exact lines,
  tick and (for the softer two) table levels and decays, so an approved strength stays exactly as
  heard: render the new version and match each approved layer against the page's audio, gain fitted
  (−110 dB or further is the same sound). A table is shared: to move it for the hard hit alone,
  move it and give the softer readings the opposite `stable:` step.
- **Read each softer reading's table levels before its bands.** "Sounds more like a bass drum than
  a snare edge" was the soft reading playing the 50 Hz table 16 dB up and 2.3 times longer than
  the hard; "a weird resonance overlaid" the middle reading's 343 Hz table 9 dB over its take's
  line; "white noise with a cowbell in the start" (the hi-hat's foot splash) a 40 Hz table's one
  overtone at 12.6 times, 508 Hz, 6 dB up in the middle reading, every other part 10–20 dB under
  its take. The cymbal sizzle edge's "low pitched body" was a table playing 228 and 115 Hz.
- **Taking a loud part out raises the rest** (the page matches the body's loudness): with the
  splash's 508 Hz down 16 dB, its strike read 8.7 dB bright and its tail stood on the recording's
  hiss; both trimmed after (`tick:`, the high bands' first two points, `drum_hiss.py`).
- **A band must not swell where its take falls.** "A weird thiuv sound" on the rim click: its
  3.5–5.3 kHz band's 170 ms point stood over its 60 ms point (raised to carry the rim's 4.3 kHz
  line), so that band swelled 8–10 dB over the take while the bands above died: a falling whistle.
  A curve rises after the strike only where its take's does.
- **"Too high pitched" can be the balance of lines.** The soft rim click's strongest lines were 1371
  and 1568 Hz where its take's is the rim's 841 Hz; 6–7 dB off the two and 5 dB onto the rim line.
  Raising the rim line further made the gate read the rest pitch at a lower line within 12 dB of
  it (756, then 375 Hz): that reading is fragile on a rim stroke; the spectra decide.
- **"Original has shorter decay"** (the snare mallet): two tables with 0.6 and 1.05 s T60s and the
  metal 4–10 dB over from 60 to 640 ms, every strength; the tables' decays ×0.6 and the bands'
  60, 170 and 500 ms points 5 dB down put each band within 3 dB.
- **"Too clean" is the bands' noise.** The quarter-open's soft reading had a noise share of 0–0.04
  in its bands from 400 Hz up where its middle and hard readings have 0.06–0.14 (`softer_tone`,
  the third number), and fewer partials: pure lines. Its "rattle" is that noise, not a wobble in
  level (the level's 1 ms modulation is the same, model and take).
- **"The attack is a bit off"** (the Tom 15 rim click's middle): its highs a spike at 0 ms (the
  tick) and 5–8 dB under the take for the next 6 ms; the take's click is a 6 ms burst. The tick 8 dB
  down and the high bands' 2 and 7 ms points up put it within a few dB (`click`).
- **"A second crescendo after about a second", "a rattle in the tail"** (the hi-hat half-open's
  middle and hard): their band curves fell silent by 4 s, steeply after 1.5 s, where the takes fall
  about 20 dB/s on past 2 s; the middle take stood 3–6 dB over the model from 0.45 to 1.2 s, heard
  against it as a swell. `late:` at the take's 20 dB/s and the middle reading's 500 ms and 1.5 s
  points up put both envelopes within a few dB of their takes. The longer tails then stood on the
  recording's hiss: `drum_hiss.py --keep` cuts there and leaves the approved readings as heard.
- **"Like it is hit once... and then once more when the pedal is closed", "too long envelope"**
  (the hi-hat's foot chick): the takes touch at 2 ms, dip 6–14 dB from 4 to 14 ms, then sound
  their body (from 10 ms on the middle hit, 18–40 ms on the soft); the model was one hit, its low
  tables (48, 76 and 90 Hz, T60s to 1.1 s) the "body of a snare", and 4–7 dB long from 40 ms. The
  two lowest tables off, the third's T60 halved, every band's 60, 170 and 500 ms points 4–6 dB down;
  the dip is each band's 7 ms point 8–16 dB down and its 2 ms point up, and on the soft hit the
  third table 8 dB down too: a table sounding from its first millisecond fills a dip.
- **The page's pictures scale each file to its own loudest cell**, so a fix the body-matched
  `bands` shows plainly can barely change the difference picture.

## The brushes' and mallets' gate flags, 2026-10-17

Before the owner heard them: the flags the gate raised on the brushes and mallets, each traced to
its part with the gate's sources (which part plays the flagged line, and how loud against the
whole) and `target/hand/near.py` (every table overtone and exact line near a frequency, with each
reading's table level and decay). Versions in each drum's folder, the days' scripts in `target/hand/days/2026-10-16-artic3` and `-artic4`.

- **"The bands, its line at X Hz" is an exact line** when its band has no partials: a band's lines
  are its scattered partials and the exact lines that fall in it. A band with neither is all noise,
  so a low ring from "the bands" with no line named is a noise band's level (the Tom 18 brush's soft
  73 Hz, its 50–76 Hz band 15 dB down to 500 ms).
- **The softer readings' tables again.** The open hi-hat brush's 104 and 118 Hz (21–36 dB over) were
  table 4, played 12–14 dB up and 1.7 and 4 times longer by the soft and middle readings than by
  the hard; the Ride 22 brush's middle 162 Hz (+34 dB) its table 4, 30 dB down. The China brush's
  hard 191 Hz (+12) was table 3: down 12 dB, and the softer readings 12 up to stay as they were.
  The Tom 15 brush's middle 174 Hz (+17) was table 2's third overtone, 15 dB down on that line.
- **A short table's tail rings on.** The sizzle ride mallet's hard 229 Hz (+18 dB) came from a 209
  Hz table with a 20 ms T60 and a 5 % tail at 13.9 s: the tail at 0.5 % put it through. The tail is
  shared, so the middle hit's rest moved from its take's 169 Hz to 323 Hz.
- **Raising the body against loud lines makes the body loud.** The Tom 18 mallet's soft lines at
  104–288 Hz stood 12–13 dB over; its 58 Hz table 12 dB up brought them to +6 and the 58 Hz itself
  to +16. The lines are the soft reading's exact lines, and their levels 10 dB down only raised
  their bands' other lines (87, 100 and 127 Hz to +15–22); their trims 10 dB down left 100 and 248
  Hz over. `bands` then showed the whole soft reading 5–29 dB over its take from 10 ms on, worst
  from 400 Hz: a reading that far off is its curves, not its lines. `target/hand/bands_to_take.py`
  turns `bands` into `band:` edits, each point from 7 to 500 ms down by its window's excess less 2
  dB (never up); one pass left one line over, the 100 Hz, and its trim put the soft hit through.
- **Compare the spectra before chasing a rest.** The Tom 22 brush's hard hit "rings at 72 Hz where
  the take rests at 44 Hz", and at 160–400 ms its strongest lines sit within 1–5 dB of the take's
  (45, 78–88, 114–117 Hz): the reading, not the sound. The snare brush's hard hit "at 52 Hz where
  the take rests at 342 Hz" was not: the take rings its head at 152–219 Hz and 342–393 Hz there,
  and the model's lines were 10–17 dB under, its bands nearly silent by 170 ms. Lowering the 52 Hz
  line by its level or its trim changed nothing; the listener's strongest model mode was at 79 Hz,
  where no table or exact line plays: band noise in the gap. The hard reading's 153 and 218 Hz
  tables up 14 and 8 dB (the softer readings' `stable:` the opposite) and its 117–417 Hz bands'
  170 and 500 ms points 10 dB up brought those lines within 1–5 dB of the take's; the rest then
  read 118 Hz, the take still 342. The sizzle ride mallet's middle hit, "323 Hz where the take
  rests at 169 Hz", has both lines within 2 dB of its take's.

## The sizzle cymbals' rattle, 2026-10-19

The owner on the sizzle ride mallet and the sizzle crash brush: "high frequency sizzle that goes in
and out on the original. Like 1 Hz amplitude modulation", then "sizzle or metallic rattle", heard
on every sizzle cymbal, the ones approved "good enough" too.

- **What it is.** The originals' 4–16 kHz, in 5 ms frames about their 1 s running median, falls a
  little and then jumps back up 3–5 dB within 20 ms, 0.3–6 times a second at random: the rivets
  kicked loose again (`drum_gate.rattle`, `drum_hand.py rattle`). The level scatters 0.6–2.3 dB
  about its decay; every model scattered 0.3–0.5 and never jumped, approved or not. The soft and
  middle brush strokes have none in their takes either: a light brush does not kick the rivets.
- **Where.** The jumps move together from 3.5 kHz up (with the 8–16 kHz: 0.4–0.8 at 4–8 kHz,
  0.66–0.89 at 16–22 kHz) and deepest at the top; under 2 kHz the swings are the cymbal's own modes
  beating, each on its own (correlation 0.0–0.3). Read in 250 ms windows the takes also hold their
  highs longer: the sizzle ride mallet's soft hit falls 9 dB from 0.5 to 3 s where its model fell
  28, the earlier hiss cuts having taken the rivets' ring for the recording's noise.
- **The part.** `Rattle` on the metal, a reading each: kicks at random `rate_hz` a second, each
  lifting the bands over 2.6 kHz by `jump_db` (by octaves, 1 at 10 kHz) and falling back over
  `relax_s`, the lift taken about its mean so the curves keep their level; `rattle:SLOT=R,J,T` sets
  it by hand. Its first guess from a take: R its kicks a second, J its rise, T = 2·scatter²/(R·J²)
  (shot noise's variance), then read back with `drum_hand.py rattle`.
- **Fitted by simulation, not by renders.** One render's reading is one draw: at 0.3–0.6 kicks a
  second its 3.5 s may hold none. `target/hand/days/2026-10-19-rattle/fit_rattle.py` cuts the model's
  render without a rattle into the metal's bands, plays the rattle on their frame powers as the
  synth does, and averages the gate's reading over 16 strikes, so each strength's R, J and T match
  its take's kicks, rise and scatter on average; a render then confirms it (within the take's own
  spread: kicks within one in the window, scatter within 0.3 dB).
- **Its draws are its own, each strike's.** The kit's patches share one seed: drawn from it, every
  sound's first kicks fell in step, and the rare ones' first wait (4.2 s at 0.57 a second) left
  their soft hits with none. Each strike draws anew from SplitMix64 (xorshift64*'s first draws from
  seeds a few bits apart kicked in step too), its seed mixed with the rattle's own settings.
- **It does not die with the ring**: the takes kick 1–8 times a second down to 10 dB over their
  floor. Where a take sinks to the recording's floor, the hiss covers it; the model's late ring
  must then stand under that floor by its rattle's peaks too, or the gate's hiss reading (its
  loudest 200 ms) rises by them (the sizzle crash mallet's soft −10.8 to −1 dB). `drum_hiss.py`
  cuts there, after the rattle.

## The bell notes on the sizzle cymbals, 2026-10-19

"Too much cowbell and too little noise", "too bell like ringing", "a metallic cowbell like duck
sound in the attack", "sounds more like a gong than a crash", "too pitched gong sound in the
attack", "much deeper gong" (the sizzle brushes, mallets and edge). The gate passed every one: its
louder lines are 40–400 Hz over 0.1–1.1 s. The attack's lines, 300 Hz–8 kHz over 10–250 ms, model
against take (`target/hand/days/2026-10-19-rattle/attack_lines.py`), named each.

- **The cowbell is a line the take plays weak, standing alone.** The sizzle crash brush's soft and
  middle: 396 Hz 14–20 dB over the take, a table's overtone the build's soft reading had raised
  19–23 dB, while the take's strongest lines (455 Hz) and all its highs from 1 kHz stood 13–35 dB
  under: "too little noise" was those highs. The sizzle ride brush's "duck": 773 and 1309 Hz,
  15–16 dB over, where its take's strongest late line, 323 Hz, was 52 dB under.
- **Lines raised to fill the gate's "lacks" become the bells.** Most of those lines carried trims of
  +8 to +16 dB, or a reading's `sline` of +19 to +23, from fixing missing lines: read the attack's
  lines before raising one.
- **A line under its band's noise ignores its trim.** The soft brush's 456 Hz, +18 dB on its trim,
  moved nothing; +36 put it 12 dB over the take. Its band's noise and its louder neighbours hid
  it: lift by the reading, not by the arithmetic.
- **"Deeper gong" was a missing low line.** The sizzle edge's soft take rings 229 Hz strongest over
  its first second; the model had nothing there, 35 dB under (its 179–273 Hz band 25 dB under), and
  a 393 Hz pair 14 dB over: a soft line trimmed out at 225 Hz moved to 229 Hz and raised, its band
  15 dB up and a 227 Hz table 12 dB up and 2.5 times longer.
- **One line can be too sharp as well as too loud.** The sizzle ride mallet's middle "pitched gong":
  its 458 Hz 7 dB over, where the take's line is 448 Hz; moved there (`exactmove:`) and down.

## The owner's third notes on the articulations, 2026-10-20

The forty-two rows he marked on 2026-10-19 (twenty drums), worked after the machine's reboot
that night. Each noted drum's page version was copied as `v0` and every version's edits and
readings sit in a numbered job under `target/hand/queue/` (`run.sh` runs them one at a time, the
logs in `done/`); the days' work under `target/hand/days/2026-10-20-notes/` and `-2026-10-19-rattle/`, the local
helpers beside them in `target/hand/` (`tables.py`, `near.py`, `pairs.py`, `trims.py`,
`bands_to_take.py --up`, `wobble.py`, `swells.py`, `onset2.py`, `approved_off.py`). What held:

- **Read a reading's raised lines first.** "A ringing sound in the beginning", "completely off",
  "horrible", "too high pitched", "too much body" were readings whose exact lines carried trims of
  +15 to +50 dB from filling the gate's "lacks lines" (the closed hi-hat brush's soft 64 Hz +50, the
  Tom 18 mallet's middle twenty lines +22 to +33, the snare brush's 50-65 Hz lines +32 to +36, the
  Tom 22 brush's soft 107-474 Hz +7 to +20). `tables.py` lists them; `trims.py` writes the edits
  that take them back to a limit. Taking them back moves the loudness match too: the snare brush
  then read 10-20 dB under everywhere until its 0 ms tick and its 73 Hz thump (the parts the match
  scales to) came down; the snare edge's soft, given its body at the take's 124 Hz, read 6-24 under
  until the body came back a little and the rest came up.
- **A table line is a "ding", a "ping", a "cowbell", a "gong".** The open hi-hat brush's "strong
  ding" was table 2's 1295 Hz line 13-14 dB over the take in the soft and middle readings; the
  closed hi-hat brush's "ringing" table 3's 1280 Hz line 28 dB over the soft's take; the ride
  mallet's "ping" table 2's 1161 Hz line 21 dB over the hard's; the Tom 18 mallet's middle played
  table 2's 285 Hz line 41 dB up; the Tom 22 brush's 539 Hz (table 2's) 18 dB over. `near.py` names
  the part behind a frequency; `attack_lines.py` shows the model's and take's strongest lines in
  the strike. A table line is lowered for one reading with `sline:` and for all with its `_db`.
- **`set:` is absolute, `add:` adds** (`set:t2_db=-11` put the snare brush's head table at -11 dB,
  32 dB up, not 11 down). A reading that changes by 30 dB after a `set:` is this.
- **A band edit that moves nothing names a table.** The Tom 18 mallet's middle 273-417 Hz (+9)
  and the Tom 22 mallet's lows did not move under `band:`; rendered with `nometal`, then with
  every table at -200, the tables alone carried the excess. Read the two renders apart before
  lowering a band twice.
- **A silent point (-200) stays silent under `late:` and `band:`.** The snare brush's and Tom 15
  brush's 50-117 Hz and 5-19 kHz had their 500 ms points at -200, so `late:` set nothing; the
  point is first raised to a level (100-130 dB up), then the rate applied. Set it 10-30 dB under the
  170 ms point, not at it: at it the snare brush's lows read 16-35 dB over the takes' from 160 ms.
- **A sizzle cymbal's late highs are its rivets, not the recording's hiss.** The sizzle ride mallet's
  and edge's takes ring in every band over 1.5 kHz to the end of their files; the gate's floor
  there is that ring, and the hiss cuts that satisfied it (v6/v7) silenced the model's sizzle from
  2.5 s where the take's goes on to 10 s (the page's spectrograms). The versions on the page keep
  the late highs at the take's level (`tail` within 1-5 dB to 10 s) with the override saying so.
  The sizzle crash brush's wash the same: `late:` at 5-8 dB/s overshot 10-17 dB at 1.2-2.4 s
  because the takes fall 20 dB to 1.5 s and then hold; the 1.5 s points were set to the takes'.
- **A beating pair in a table is a "chorus".** The snare mallet's soft reading played table 4's
  144 and 152 Hz lines 22 dB over the take at 40-80 ms: an 8 Hz beat; 14 dB down, then 8 more. The
  snare edge's "lfo modulated noise, about 10 Hz" was not found by `wobble.py` (the band envelopes'
  wobble matched the take's); its middle's 12-19 kHz stood 6-11 dB over to 80 ms and its three
  lines at 168, 174 and 177 Hz were thinned.
- **A rising band is a "chiuv".** The crash mallet's 5.3-8 kHz stood 0-8 dB under the take to 40 ms
  and 10-13 over at 80-320 ms (`bands_to_take.py`, whose window for the 60 ms point is 40-80 ms, left
  the 80-160 ms window to a `band:…:4` by hand); the Tom 18 rim click's 2.3-5.3 kHz the same.
- **"A double hit" is the take's dip.** The foot splash's middle take dips 10-14 dB at 12-18 ms
  between the stick and the cymbals meeting (`onset2.py`); the curve's 7 and 20 ms points can put
  a dip at 7 ms or at 20, not at 15: the 7 ms one, with the highs' 20 ms points up, keeps the
  second hit on time, the 20 ms one put it 20 ms late.
- **The Tom 22 mallet's hard "distortion rattle" is open.** The gate's rattle reading in 4-16 kHz
  finds the take steady (its level scattering 0.6 dB where the model's scatters 5) and kicking 0.5
  times a second: not the rivets' kind, and not modelled.

## The owner's fourth notes on the articulations, 2026-10-21

Eighteen rows on thirteen drums; he approved every other row, and the twelve drums then approved
whole went into the plugin (models 37–48) with the sizzle crash's rattle (model 16); his second look
that evening approved twelve more rows, seven more drums whole (models 49–55). The day's work is in
`target/hand/days/2026-10-21-notes/` (its `jobs.py` writes a queue job for each version, and one for
each gate onto his rows), the export in `-2026-10-21-export/`. New helpers beside them in
`target/hand/`: `match_page.py` (a build's renders against the page's audio, the strengths he
approved held at −110 dB or further), `octaves.py` (octaves from 10 Hz in four windows, model
against take) and `attack_hi.py` (the strongest lines from 2 kHz in the first 60 ms). What held:

- **Read the octaves from 10 Hz before the bands.** The bands start at the metal's `lo_hz`, but the
  page's match scales the whole signal. The Tom 18 brush's soft "has NO body" read 4–16 dB under
  the take in every band because table 1, a 41 Hz thump under the bands, carried the match; cut,
  the model rested near the take, and only the octaves showed the take's 40–63 Hz is its loudest
  from 20 ms to 1 s (table 4's 55 Hz line, rung eight times as long in the soft, then 9 dB down and
  its band's noise beside the line 12 down). The snare edge's soft take holds a 40 Hz hum, another
  drum ringing, as loud late as its body.
- **A raised table line in a softer reading is a body at the wrong pitch.** The snare edge's soft
  "bass drum" was table 3's 67 Hz line, raised 20 dB in its `softer_line`, 3 dB over the table's own
  139 Hz line, swinging the first 35 ms at 64–70 Hz where the take swings at 95–115. Taken out, the
  match moved everything else: read the decay against the strike then, not the level. The take's
  soft edge falls 30–40 dB from its strike by 80–300 ms, where the model fell 16–28, and its strike
  is a dull 100–250 Hz thock where the model's was a 400 Hz–2 kHz crack of exact lines raised to fill
  lacks.
- **A table or a line at −80 dB is off,** and a reading's `stable` or `sline` multiplies that zero:
  the snare edge's hum, lifted from −80, rendered bit-identical. To give one strength a line the
  others lack, the table goes to −79.9 dB with its lines at −79.9 under it (−160 dB in every other
  strength), then the line and table are lifted in that reading.
- **Give a change back exactly.** A table change for one strength (`tN_db`, `tN_s`, `tNoK_db`) goes
  back to the approved ones through `stable`, `sdecay` and `sline` worked out from the files at full
  precision: a factor rounded to four places moved the Tom 18 rim click's approved soft to −98 dB
  from the page. `match_page.py` after every version.
- **A table lengthened for one reading lengthens the hard.** Last round made the Tom 22 mallet's
  46 Hz table three times as long for its soft; the hard rang 5–11 dB long, its 81–123 Hz modes
  thin against it. Its "distortion rattle": with the body and modes on the take's (within 2–3 dB in
  every octave), what is left is the take's 160–250 Hz strike burst in its first 20 ms, 10 dB over
  the model's; the band holding it puts any lift near 250 Hz, so it stays open.
- **Tables start at full level at 0 ms.** Where the take builds over 10–100 ms, as a brush does, a
  table line is heard as an instant ring: the sizzle crash brush's "hi-hat cup" (its tables' 456 and
  501 Hz, 12–16 dB over in the first 10 ms, the band's points moving nothing) and the Tom 22 brush's
  "wooden tuk" (its 122 and 178 Hz tables from 0 ms, the brush's swish 12–19 dB under in the first
  20 ms). A table's attack is one for every strength: lower the table in that reading and carry its
  later level in the band, or raise the swish over it.
- **A cluster of close lines beats.** The snare edge's middle "resonance, about 10 Hz" was four
  lines between 339 and 350 Hz, two raised 6 dB to fill lacks; the sizzle ride mallet's "short ping"
  six between 1052 and 1079 Hz, four raised 3–12 dB, and a 20 ms table ring at 229 Hz at the strike.
  `near.py` lists them.
- **"A fine ping the model is missing" is the take's lines in its first 60 ms.** The free sizzle
  ride's takes ring 9.0–9.5 kHz lines (and 7.9 and 4.7 kHz) 10–19 dB over the model's there
  (`attack_hi.py`); the bands' weakest lines moved onto them (`exactmove`) and raised to the strong
  ones. The sizzle crash brush's 2.7–8 kHz lines the same: the take's colour of a cymbal, not a cup.
- **A band's first points can sit 30–45 dB under its later level.** The sizzle crash mallet's middle
  417–1490 Hz curves start at −73 and −44 dB against −26 at 170 ms, so +8 at 0 and 2 ms made no
  "attack" and +24–30 a 4 ms click. The take's mallet holds its push for 30 ms: the 7 and 20 ms
  points carry it.
- **A brush's "recording hiss"** is its highs ringing on where the take has decayed into its floor:
  `drum_hiss.py` where the gate finds the floor (the Tom 15 brush), by hand where the take is too
  short for it (the snare brush's 1.4 s).
- **When one strength keeps failing beside an approved one, start it over from the approved one.**
  The snare edge's soft took ten versions of edits on its own reading and stayed "terrible" (the
  owner: "Start over with this one... You are taking the wrong approach. The medium and har are
  approve. Can the soft really be that far off?"). Matched in loudness as the page matches, the soft
  take sits within 5 dB of the middle take from 117 Hz to 8 kHz through 320 ms; it differs in a low
  rumble and in its hiss after 320 ms. The middle's reading copied whole into the soft
  (`copy_reading.py`) and moved by the two takes' difference (`take_to_take.py`, the hiss left out)
  scored closer to the take than every patched version at once.
- **"A loud sharp attack" against "a slow rise" is read in 0.5 ms steps.** The quarter-open's soft
  take is a click of about 1 ms that falls 5–10 dB at once and builds from there; the model held
  within 1–5 dB of its peak through its first 20 ms. In 2.5 and 20 ms steps the two looked alike.
- **Noise in a brush's decay is the metal's mid bands ringing on.** The Tom 15 and Tom 18 brushes'
  highs sat under their takes' hiss floor, yet the owner heard "mid tone noise" in their decays: their
  640 Hz–2 kHz rang 5–6 dB over the takes from 300 ms, where the takes hold their bodies and hiss.

## Levels between the strengths, 2026-10-22

The owner heard the Tom 18 mallet click played fast at mixed levels: its middle reading was 27 dB
louder than its takes put it against the hard, so a hit near the middle velocity peaked at
+19 dBFS and the player clipped. The review page matches every row's loudness to its take before
the owner compares them, so a reading's level against the others is never heard there, and the
edits that keep a reading's sound (give-backs, a table's level, a band's points, the tick) move it
freely. Across the kit, 50 of 52 models had a reading more than 1 dB off; the worst 15 to 27 dB.

- **The check:** each reading rendered through the engine at its own velocity (0.15 and 0.5, the
  hard at 1), its body loudness (`drum_gate.body`) against the hard's, beside the same reading of
  its takes: the layers the page compared (the base kit's 2026-10-12 pages: the first, a middle and
  the last), four takes each. A healthy model sits within about 3 dB (the Tom 15 mallet).
- **The fix:** one gain a reading, the model minus the take: every softer table level, every point
  of the reading's band curves and its strike. The sound is the same but for that gain (−149 dB
  against the old render); where the model also plays its noise bank, which no reading holds, the
  bank's share moves (−73 to −99 dB on eight models; −16 to −19 dB on snares A and B, left as they
  were, 1 to 5 dB off). Export with one fit, the newest: older ones write modules without the
  rattle the engine now has.
- Local helper: `target/hand/days/2026-10-22-levels/level_fix.py` (`measure`, `fix`, `verify`); run its
  `measure` on any model before its export.

## The screen for obvious differences, 2026-10-22 and 23

The owner: "Some of the sounds you make me evaluate/compare are very obviously different from the
originals. I dont understand why you dont catch that." The gate reads named qualities (pitch,
strike, lines, hiss) and passed hits whose whole body sat 15-30 dB off in places. The screen reads
everything at once. It is the listener's (`listen screen`, mxm-tools' `src/screen.rs`; the owner,
2026-10-23: "Should this method not be part of the listener?"), and `tools/drum_screen.py` runs it
over a site: model and take from their onsets, matched in body loudness, every 5 ms in third
octaves from 20 Hz to 16 kHz (each band's window long enough for it, its energy over 20 ms),
A-weighted, the cells within 60 dB of the take's loudest, each take's noise taken out. A hit is off
where over 15 % of it, by loudness, is 10 dB away and well over two takes' own difference, one
patch carries over 15 % of its loudness, or its tail (the gate's sustain, the noise out of it)
stands 8 dB short past the takes'.

- **The original is the standard, its noise aside** (the owner, 2026-10-23: "Remember that the
  approved ones are not the gold standard. The original one is."). The thresholds sit under where
  the models the owner sent back on 2026-10-22 stood (20-80 %, the snare brush release 80 %); an
  approved model the screen flags differs from its take and is looked at again: the 18-inch tom
  mallet's middle (22 %: its strike's 127-508 Hz 11-16 dB under the take for 50 ms).
- **A take's noise is no part of the drum** (the owner, 2026-10-23: "Many of the drums have a
  noise floor that is interfering ... Noise does not change tone or spectrum but the real sound
  does"). Big Rusty's takes fade out over their last ~40 % and end in the export's dither alone,
  the noise faded under it, so each band's noise is read where it first holds still after the
  strike under -95 dB of a third octave's mean power in the recording's scale (the solve's
  `recording_noise`, newdawn-9a77); a gate file's gain back to that scale is read from its end,
  where the dither's 8-16 kHz stands at -95 dB in every take. Read from the end alone, the soft
  damped kick's off patch spread from 18 Hz to 18 kHz, and the snare edge's approved soft read 20 %.
- **A-weighted**: by power alone the snares' 18-90 Hz (the room, the other drums) decided their
  share; the first version had counted the highs 3-12 dB more by its spectrogram's scaling.
- **Of the gate's checks, the sustain alone separates the obvious** (the soft damped kick 14 dB
  short, every snare brush release 10 dB): the rest pitch and the missing lines come from the
  listener's believed modes, which can call a line missing that stands 2-4 dB under the take
  (the coated snare rim's middle, 307, 395 and 416 Hz).

On the page on 2026-10-22 it flagged four rows, each to one place: the kick tom-holder click's soft
missing 640-2560 Hz in its first 50 ms, the damped kick's middle 15 dB too loud under 160 Hz.


## The held snare articulations, 2026-10-23

A gate failure keeps a hit off the page, with no override (the owner, 2026-10-23). Four snare
articulations came off for it. All four went back with the gate and the screen passing at every
strength, no override: the tambourine rimshot (rows 178–180, screen 1.8–5.9 %), the shell click
(172–174, 2.1–8.7 %), the tambourine (175–177, 1.1–2.9 %) and, once the gate read the rest on its
lines (2026-10-24, above), the concert tom sidestick (187–189, 1.4–4.9 %; below). Versions, readings and
each one's log in `target/hand/<drum>/`, one queue job a round. What held:

- **A line the listener calls missing is raised by what the model measures, not by its deficit.**
  The deficit is read against the listener's level floor: raised by it, the rimshot's hard 346 and
  372 Hz stood 11–13 dB over the take and the tambourine's soft 245 Hz became its rest pitch. The
  next round trimmed each by its measured excess (`lines_fix.py`: take, second take and model per
  window, in dB against the take's top, with the slot's nearest exact line; `ring_fix.py`: the
  listener's ringing-line findings with the exact lines within 8 Hz).
- **The build's meet left lines under 120 Hz 15–26 dB over the takes**, on the tambourine and the
  rimshot, by their trims: set back to 0, they sat at the takes' level, and the tambourine's middle
  no longer rested at 58 Hz. newdawn-9a77's resolver drops the meet where the solve follows.
- **A line moved between bands renormalizes both.** The shell click's 1055 Hz line moved out of
  band 7 lifted that band's other lines, and its curve came down 6–8 dB at 60 and 170 ms.
- **The sidestick's soft rested at 51, 76, 387, 239 and 233 Hz over ten versions** while its 153 Hz line
  stood within 2–5 dB of the take's in a 2 Hz band from 20 to 500 ms. The take's 160–400 ms holds
  one mode, 153 Hz at −52 dB; the model's held whatever else rang over the take there: 387 Hz, then
  its 241 Hz line, 10–13 dB over the take's at 140–220 ms. Its beating clusters (329/332/335,
  360/363/364, 194/196 Hz, where the take rings one line each) were thinned to one line each.
  Cutting the 241 Hz line 8 dB moved the render's rest to 154 Hz (`try_rest.py`), the build's to
  233 Hz: its 230 Hz line, which stands under the take's. Its 135, 154, 173 and 233 Hz lines now sit
  within about 5 dB of the take's, its peak within 0.5 dB and its body in 60–400 ms within 1 dB; with
  the take's own 117–179 or 100–480 Hz swapped in (`swap_band.py`) it rests at 165 or 692 Hz. Where
  the levels match, what the listener finds is not a level the model has wrong, so it stopped there.
  Read on its lines, v10's soft passes: the take's 153 Hz stands level with the take's in it, its
  233 Hz 11 dB under the take's there.
- **A soft reading's bands cut lift its lines.** The page matches body loudness, so the sidestick
  soft's bands cut 4–12 dB raised its 195, 230, 241 and 331 Hz lines 10–12 dB over the take and its
  screen to 35 %; it started again from the version before.
- **Flags the gate leaves on them**, differences from the takes the screen passes: the shell click's
  strike lines at 2.7–4.0 kHz 15–17 dB over the take (two takes' worst +3 to +6); the rimshot's
  middle and the tambourine's hard 50–100 Hz octave 22 and 16 dB over at 50 ms (two takes +6, +4);
  the rimshot's hard take rattles at 5–10 kHz every 60–80 ms after 200 ms, the tambourine's jingles,
  which the model lacks.
- Local helpers in `target/hand/`: `lines_fix.py`, `ring_fix.py`, `lines_at.py` (levels at given
  lines per window), `line_env.py` (narrow-band envelopes, take, second take and model), `modes.sh`
  (the listener's rest pitch and modes, model and take), `try_rest.py` (gains per frequency on a
  render, its rest pitch read) and `swap_band.py` (a band of the take in place of the model's).

## The damped kick's soft, 2026-10-25

The owner on the damped kick's soft (row 154, v17): "Still sounds like the decay of the primary tone
is too short". Four rounds, each one queue job of one or two versions (`target/hand/rkickd/log.md`);
v24 is on the page, passing the gate at every strength and the screen at 12.5 % (v17 13.9 %), its
middle and hard the approved v17's. What held:

- **Read a part's share by least squares, not by its render alone.** The page matches each render to
  the take's loudness, so a part rendered alone comes back at the take's level. Its gain in the whole
  is read back by least squares (`parts_track.py`); the tables and the metal then summed to the whole
  within -147 dB. v17's soft low tone was table 4 alone, its 70.4 Hz line over its 38.8 Hz one,
  10 Hz over the take's 40-46 Hz and gone by 100 ms.
- **A table's decay lengthens all its lines.** `sdecay` on table 4 let its 70.4 Hz line ring on,
  too high, and matched in body loudness the strike read 7-8 dB dull and the screen 28 % off. The
  tone moved onto the 38.8 Hz line instead (`sline`), twice as long.
- **A line turned down takes its band's attack with it.** With the 70.4 Hz line 13 dB down, the
  first 50 ms read 7-18 dB under the take at 63-101 Hz (`attack_bands.py`), where the screen's off
  share sat. The metal's band 2 (64-104 Hz) raised 12 dB at its 0-20 ms points and 6 dB at 60 ms
  brought the attack back without the table's ring; 18 dB went past the take, and the body match
  then pulled the sustain 9 dB short.
- **Past 150 ms a part is out of the body match.** The hit stands over 20 dB under its loudest
  there, so raising band 0 (25-40 Hz) 5 dB at its 170 and 500 ms points put the low end within
  1-3 dB of the take from 180 to 540 ms (`low_track.py`, `low_tail.py`), and the rest stayed where
  it was.
- **What is left: the glide.** The take's first half cycles glide 58, 46, 38, 30 Hz over 40 ms; the
  model's sit at 40 Hz from the start, and 30-120 ms it falls about 5 dB faster than the take. A
  table's glide is its own setting and the strength controls only scale it, so a glide on the soft
  alone would move the approved hard too: that needs a change to the voice.
- Local helpers in `target/hand/`: `parts_track.py` (part gains by least squares), `low_track.py`
  (the strongest 25-120 Hz peak per 40 ms), `attack_bands.py` (third octaves over the first 100 ms)
  and `low_tail.py` (the 25-40 Hz band to the end), each take, second take and model.

