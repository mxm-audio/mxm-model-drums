# Modelling a cymbal

The route from a recorded cymbal to a TWF patch, as Big Rusty's nine cymbals and hi-hats took it
(2026-10-09 to 2026-10-12; the owner: "they are good enough now"), and the shorter way the next one
should take. A howto, not a contract: the contracts are the DSP crate's
[`AGENTS.md`](../crates/mxm-model-drums-dsp/AGENTS.md), the measurements behind each rule are in its
[`NOTES.md`](../crates/mxm-model-drums-dsp/NOTES.md#fine-tuning-a-drum-in-full), and the drum route
this one branches from at its §3 is [`adding-a-drum-model.md`](adding-a-drum-model.md).

## Why it took four pages

The owner reviewed four pages over three days, and the cymbals were rebuilt nine times, some or all
of them, at about an hour and a half for the full set. The first page's main note, "the model is too
low in pitch or resonance. Sounds like 2 semitones" (and on the china, "the original rings out to a
much cleaner tone that is more metallic and less white noise"), came back on every page. It was
fixed an hour and a half after the lines were first compared one by one.

- **Every check that was trusted was blind to it.** Band levels, spectral centroids and the
  listener's octaves (to 0.7 s) all read energy per band. The model had as much in each octave as
  the take, but at other pitches: the take's clean ringing lines at 0.8–5 kHz, 25–50 dB over their
  floor, were 15–45 dB weak or missing. Each page fixed something those measures did show (low end
  at the strike, a band's rumble, beat rates, a "brrr"), was reported as answering the note, and the
  note came back.
- **Only the hardest strike was measured.** The soft and middle hits were the hard one under the
  velocity's controls. A soft strike rings clean lines where a hard one is mostly noise, and from
  the second page on the owner's note was "only on the soft and middle".
- **The spectrograms were not looked at.** The missing lines showed on every page as horizontal
  lines in the take that the model lacked, and on the second page the owner circled them (the owner,
  2026-10-12: "It is also visible on the spectrograms, have you even looked at them?").
- **The search moved what had been read right.** Judged by a listener that heard tone only as
  octaves, and a hit only to 1.6 s, the step method raised the crash's 546 Hz table 4.6 dB and its
  lowpass an octave, and held a 472 Hz line 21 dB over its reading after 2 s.

## The short way

1. **Look before building.** Each layer's spectrogram, soft, middle and hard: where clean lines
   stand over the noise, and how that changes with the strike. `listen describe` lists each span's
   lines and floor (`tone.ring_lines`, `tone.ring_floor`).
2. **Build as read first** (`--passes 0`: the nine cymbals in about 20 minutes) and check it against
   the takes (next section). A reading that is wrong cannot be searched right, and a stepped build
   costs several times as long.
3. **Then step it** (`--passes 2`). The step method moves only what the reading leaves: the
   tables' attacks, glides and phases, the animated filter and the click, the cymbal section's
   level, and the softer strikes' controls. The bands (`metal.tsv`, beside the patch) and the tables'
   levels and decays stay as read (below). Compare the stepped build with the build as read on the
   same checks, not only on the listener's count.
4. **A note that comes back means the measure is blind**, not that the fix was too small. Before
   rebuilding, find a measure that shows the fault on the last version and not on the take, at the
   resolution of what is heard (a cymbal's tone is its lines), and teach the listener to hear it.
5. Builds run one at a time, at below-normal priority.

```bash
# In crates/mxm-model-drums-dsp; the manifest is local, never committed
cargo run --release --example model_drums_kick_synth_fit -- <manifest.tsv> build --drum <cymbal> --metal yes --passes 0 --out <dir>
cargo run --release --example model_drums_kick_synth_fit -- <manifest.tsv> build --drum <cymbal> --metal yes --passes 2 --out <dir>
cargo run --release --example model_drums_kick_synth_fit -- <manifest.tsv> page --drum <cymbal> --rung 14 --from <dir> --site <site>
```

`--lines <lines.tsv>` reuses the lines an earlier build read. The build judges with the
mxm-listening its `Cargo.lock` pins: a change to the listener reaches it only once mxm-tools is
pushed and the lock moved (`python ws.py update`).

## Before a page reaches the owner

On every hit, soft, middle and hard, each against its own layer's takes:

- **The spectrograms**, the model's beside the take's, and the map of where the model is louder or
  quieter. Read every drawing the owner left on the last page.
- **The lines.** `listen compare` names the take's lines the model lacks, each read at the model's
  floor there (`tone.line_level`). On the soft crash it found 13 on the third page and 5 on the
  approved one; on the soft open hi-hat, 16 and 1.
- **The bands over time**: each band's level against the take's at the strike (the first 60 ms),
  at 0.3–1.5 s and at 1.5–3 s (`tone.ring_octave` past the octaves' 0.7 s).
- **The late ring**, which the listener's 1.6 s does not reach: the tables' lines against the take's
  from 2 s on, and the beat rate of each close pair.
- **Each of the owner's last notes, with the measure that shows it**, for this version and the last,
  under its hit on the page, so the owner checks a fix rather than hunting for it.
- **The listener's count** last. When it disagrees with the lines and bands, the page says so: on
  these cymbals it rose on soft hits whose lines and bands came closer, and the owner's ear sided
  with the lines.

The page is the fitting guide's §2 review format, served with `ab_serve.py`. No tool here writes it
from a build's renders yet.

## What the build reads, and why

`build --metal yes` (`examples/twf_build/metal.rs`) reads the takes into the voice's `Metal` section
(`src/synth_kick.rs`): geometric bands, each a table of partials over a noise floor under a level
curve, beside up to four drum tables for the long-ringing lines. Each reading below is there because
a page went to the owner without it, or nearly did:

| The build | Without it | Found by |
|---|---|---|
| The stick's tick is one spike with its lowest frequencies filtered out | A one-signed pulse carried very low energy: the crash's 76–117 Hz stood 20 dB over the take at the strike | "lower", "darker", "muffled" |
| Each band is cut from the whole take before its level is read | A few milliseconds at the strike cannot tell 60 Hz from 600 Hz, so the strike's mids read as low bands | the same |
| A band's noise is as sharply band-limited as its tones, and its reading never exceeds the take's own level there | Gentle filters spilled louder bands into the lowest, and the tabled lines' starts leaked into the bands under them: the stack's lowest bands read up to 20 dB high | "more LF noise" |
| Lines ringing `LONG_T60_S` or longer go to the tables; a long line beside a louder short one (`CLOSE_HZ`, `PAIR_T60_S`) stays out with it | One band curve cannot hold the crash's 27 ms line and its 8 s one; the open hi-hat's 52 Hz rang alone where its 50 Hz partner cancels it | the listener, on the hard hits' low bands |
| A table's lines sit on a grid fine enough that each pair beats within 0.05 Hz of the take, and a table is rooted where all its lines fit | The stack's 920.7 and 922.1 Hz merged into one line; the open hi-hat's 94 Hz played near 130 Hz | measuring the beats and the low bands |
| A sparse low band (`SPARSE`, `SPARSE_BELOW_HZ`) plays its lines exactly | Random partials a few hertz apart beat near 10 Hz | "brrr" |
| A table's slow tail is read from the take's late seconds, and never stepped | Stepped by the first 1.6 s, the crash's 472 Hz held 21 dB high after 2 s, beating with 481 Hz | "the brr sound… starts after about 2 seconds" |
| Every layer is read: its bands over time, each table's level and decay, and its own tone (partials, floor and exact lines, the last places going to the lines standing furthest over the floor). The voice blends the two readings either side of a strike's velocity | The softer hits were the hard one turned down, and above 2 kHz their partials fell at random pitches; on the soft open hi-hat two lines rang as long as its 645 Hz, one beating with it 9 times a second | "lower in pitch/resonance", "more muddy", "the original is ringing better", "the model looks more on and off", on the soft and middle hits |
| The tables' levels, their lines' levels, T60 and lowpass stay as read in the step method | Stepped by octaves to 0.7 s, the crash's 546 Hz table rose 4.6 dB, and its soft hit's 500–1000 Hz rang 5 dB over the take | "the model is lower" |

What the owner's words meant, with the measure for each: mxm-drum-machine's
[`docs/drum-model-fitting.md`](https://github.com/mxm-audio/mxm-drum-machine/blob/main/docs/drum-model-fitting.md)
§7, *Reading the owner's words on an acoustic drum*.

## Not modelled yet

Left as approved on 2026-10-12, for the next round:

- **The stack's mids ring on** after about a second, 25–29 dB over the take at 1.6 s: the take's
  fall speeds up, which the tables' two stages cannot follow.
- **The sizzle crash's rattle**, on and off from about 2 s: nothing in the voice makes the rivets.
- **The sizzle ride's middle hit**: 250–500 Hz about 10 dB over the take in the first 0.3 s, and
  the take's sharp tonal "ping" at the strike.
- **The sizzle cymbals' highs** are a little dark.
- **The ride's 837 Hz** rings on after 3 s and beats with 847 Hz: they share a table, and grouping
  lines by how they fade late as well as early would split them.
- **Some soft hits** have a short bump at 60–125 Hz in the first 0.3 s: low sympathetic lines (the
  kick and toms ringing along) start at full level where the take's swell up.
