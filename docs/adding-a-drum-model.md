# Adding a drum model to mxm-model-drums

The route from a recorded drum to a model a slot plays, as the Ringing kick took it
(2026-09-29/30). The technique itself — its parts, their laws, why each is so — is
[`drum-synthesis.md`](drum-synthesis.md). A howto, not a contract: the contracts are the brief
([`briefs/mxm-model-drums.md`](briefs/mxm-model-drums.md)), the DSP crate's and the plugin's
`AGENTS.md`, and [`drum-model-fitting.md`](https://github.com/mxm-audio/mxm-drum-machine/blob/main/docs/drum-model-fitting.md), whose §7 holds the lessons this
route rests on. The history, with every number, is
`plans/plan-mxm-model-drums-synth-kick.md` (`plans/plan-mxm-model-drums-synth-kick.md` in the private archive) and
`plans/plan-mxm-model-drums-plugin-v1.md` (`plans/plan-mxm-model-drums-plugin-v1.md` in the private archive).

**The route as a tool** (2026-10-08): the synth fit's `build` mode takes §2 to §5 with no hand step —
it reads the lines, groups them into tables by how they die, fits the animated filter to what they
leave, and fine-tunes by the step method — and `judge` reads a patch by the same ruler as the
hand-tuned kick. What it reaches, drum by drum: `plans/plan-synth-snare.md`. Its patch is a start
for §4's hand, and §8 still needs the owner's approval. A cymbal or hi-hat branches at §3, into the
voice's cymbal section: [`modelling-a-cymbal.md`](modelling-a-cymbal.md), with the checks every
page needs before it reaches the owner.

**The one rule** (the owner, 2026-09-29): "The goal is realistic drums. Not physical modelled in
itself. That is just the tool." Any real-time synthesis is allowed, and the inside may be as
complicated as it needs to be; the controls stay few and plain.

## 1. The ruler, not the source

- Pick **one drum at one listening point** from the research-only recordings, with several takes of
  a soft, a middle and a hard layer. The manifest naming them is local and never committed (the root
  [`AGENTS.md`](../AGENTS.md) *Research citations*; in full, mxm-kit's
  [`docs/collection-rules.md`](https://github.com/mxm-audio/mxm-kit/blob/main/docs/collection-rules.md#research-boundary)
  *Research boundary*).
- **The recordings are the ruler.** The listener (mxm-tools' `crates/mxm-listening`) judges a render
  against the takes of its layer and counts *established differences*; the takes against each other
  set the floor (Virtuosity's hard kick: 3–12). The owner's ear is the last gate, not a tuning loop.
- **Nothing read from a recording ships as a curve, and nothing breaks a patent.** Stored
  per-partial pitch and amplitude envelopes split from a recording, plus a residual, is Roland
  US 11,127,387's claim 1. What ships is a patch of laws — waveforms of set overtones under
  **shared** envelopes, filter laws — tuned by listening. How many waveforms, envelopes or filters a
  drum takes is whatever works (the owner, 2026-10-09: "There are no rules for how to get it to
  work. Just that we should not break the patents. Everything that works is fair game. more
  waveforms, mor filters etc.").

## 2. Read the drum, to learn its structure

Before building, find out what the drum is made of. The synth fit's `analyse` mode
(`crates/mxm-model-drums-dsp/examples/model_drums_kick_synth_fit.rs`) reads a whole engine from one
take: the listener splits lines from noise, the lines are fitted to the take's waveform in their
band, and what they leave is read as the animated filter's law. Its render is a diagnosis — which
overtones exist, which glide, which die together, where the noise rings — and a starting point for
the laws. It does not ship (§1).

What the kick showed: a body gliding 90 → 82 Hz within 80 ms beside a steady line holding the ring;
a second skin of short lines at the strike; a long low ring; and a narrow noise ring near 560 Hz that
builds for 30 ms and sinks toward 450 Hz over the whole sound.

## 3. Build forward: tables, the animated filter, a click

The voice is `SynthKick` (`src/synth_kick.rs`); its sections are general, not a kick's.

- **Tables** (the owner's, 2026-09-30: "a waveform/long sound for the drum, with set overtones. That
  can then be filtered like a subtractive synth"). Up to three wavetables, each a **group of overtones
  that die together** — the kick's body, its second skin with the strike's lines, its long ring. Each
  overtone has a ratio, a level and a start phase, rounded to a whole multiple of a common step (1/128
  or 1/256 of the pitch) so one period loops (the owner: "1/2 + 1/4 = 2/4 + 1/4"). Each table has a
  glide in two stages (a slow drop and a fast chirp at the strike), an attack, a two-stage envelope
  and a low-pass whose corner moves.
  - **Spread the phases.** Every overtone from phase 0 makes one sharp first swing.
  - **What a group costs:** one envelope for the group cannot give neighbours their own lives. Split
    a group when the listener shows it (the kick's first tuned tables: 51 differences against the
    fitted engine's 30, and "almost perfect" to the owner).
- **The animated filter**: white noise through third-octave bands, each with its own noise and
  calibrated as the analysis reads it, whose levels follow a law — a broad band with a spectrum, a
  rise, two stages and a darkening tilt; the strike's contact, a level and a T60 per band; up to four
  rings whose centres move. It is where a drum's ringing noise lives.
- **A click**: a short band-passed noise, the beater's or the stick's tick.
- Every section is exactly off at level zero and costs nothing there; the mix is the sum of the
  sections alone (a test holds it).

## 4. Tune by the step method

The owner's method (§7 of the fitting guide): **measure first, then one step to each side** of each
setting, keep the closer side or halve the step, setting after setting, passes until one brings
nothing. The fit's `steps` mode runs it against the takes; `render --try name=value,…` is the fast
loop for a person's hand. The settings come in rungs, so a search holds what it should not move. The
kick's hard layer went from 70 to 38 established differences by steps alone. A try moves its setting
about one time in three, so `build` tries the next settings ahead on the machine's cores and throws
away the tries after one that moves: the same result, sooner.

When the attack is wrong, **look at the strike up close**: the first 30 ms of the render over a take,
as a picture. A first swing too big or a cycle late shows there before any number names it.

## 5. The softer hits: velocity as a morph of the controls

Tune the hard layer first; it is the preset. Then the softer layers are **the same patch under
different controls**: `SynthKickSpec::velocity` holds the editor's `Controls` at the softest strike
— lower, darker, less beater, a longer ring — and a strike at velocity `v` plays the preset under
`Controls::default().toward(&velocity, 1 − v)`. Fit those controls (the fit's `vs_*` settings,
rung 9) against the soft and middle layers. The kick: soft 79 → 69 and middle 65 → 54 differences,
the hard layer unchanged, because a hard strike is the preset exactly. Read the tune from the
layers' rest pitches: searched, it went where it made up for something else, the soft kick two
semitones low where the recording rests at the hard kick's pitch (the owner, 2026-10-09: "the
softer the bass drum the lower the pitch. That does not follow the recording"). Search the others
by the listener: read from the recordings instead — each control from its own measurement, or all
of them fitted to the layers' band levels — they left the softer layers further from their takes on
every drum tried (`plans/plan-synth-snare.md`, revision 7). The takes say what the drum does (the soft kick at the
hard one's pitch, gliding less); the search finds what brings the model, with the hard layer's
compromises, closest. A reading still makes a start: the wired snare's wires read from its layers let
the search move where from neutral every first step failed (revision 8). **A cymbal's softer hits
are read, not morphed**: its balance and its ringing lines move with the strike further than any
control reaches, so each layer is read as the hardest is ([`modelling-a-cymbal.md`](modelling-a-cymbal.md);
the owner, 2026-10-11: "it is not enough to measure and model the loudest sound only").

## 6. Name the controls a player turns

The editor's `Controls` are the model's handful — tune, each waveform's level and decay, pitch drop
and its time, attack, click, noise and its decay, tone — each neutral at the preset and mapped onto
the engine by `Controls::apply`, a pure function. In the plugin they become the slot's **general
controls** (`c01`…`c20`): the first seven mean the same in every model (Tune, Decay, Tone, Attack,
Velocity, Pitch drop, Pitch decay); the model's own follow; unused ones are exact no-ops. **Ranges go
far past the drum** (the owner: "It is a creative tool, so range should extend way past real
drums"): the kick's times an eighth to eight times, levels off to +12 dB, ±24 semitones, pitch drop
none to four times.

## 7. What it costs

Measure the voice (`examples/model_drums_synth_kick_cost.rs`) before shipping, section by section.
Most of the kick's cost was its animated filter; working the law out every 256 samples after the
strike's first 50 ms (every 32 before) and not running bands 100 dB below the strike's loudest took
a voice from 2.3 % of a core to 1.0 %, the counts on every layer unchanged. A cut that moves the
counts (one filter stage a band instead of two: 3–7 differences a layer) is a sound change and needs
the owner. The engine as the plugin plays it: `examples/model_drums_engine_cost.rs`.

## 8. Into the plugin

Only with the owner's approval of the tuned patch as the model's reference.

1. **The reference.** The fit's `export --from-fit <patch>` writes the patch as the body of the
   model's `reference()`, six figures, labelled tuned; its `reference` mode renders that function
   beside the patch and must read −100 dB or further apart at every velocity (the kick: −110 to −119).
   Trim its output so the hardest strike alone peaks at −1 dBFS (`OUTPUT_TRIM`, measured). A patch
   with a cymbal route's metal or a hand-tuned partial goes by `export-spec` instead, which writes
   the whole module at full precision with its trim measured (Big Rusty's kit, `src/kit/`).
2. **The model module** beside `src/ringing_kick.rs`: `reference()`, `controls()` (the general
   controls onto `Controls` and the velocity morph's reach) and `reading()` (each control's effect in
   its own unit, taken from `controls()`, which the panel shows). Its tests: zero is the reference
   exactly, each control's stated reach, 17–20 no-ops.
3. **The catalogue.** A new ID, the next unused one (the brief, Appendix A: append-only; reserved IDs
   keep their meaning), in `engine::ModelId` and `params::AVAILABLE_MODELS`, and the brief's catalogue
   row and controls table. Its `MODELS` row lists the panel's controls it ignores (`Model::ignores`,
   which the panel hides): run the ignored `a_model_ignores_exactly_the_controls_it_lists` in
   release, and its failure names them. The engine's `ModelLibrary` builds a model when a slot first asks for it,
   off the audio thread, its tables shared by every slot that plays it, and the plugin hands the
   voices over without allocating in `process()` (`plans/plan-synth-snare.md` §5).
4. **The panel.** The model's control names and hover text, and which card shows which control
   (`src/editor.rs`); the panel shows only the controls the model uses, in its own units, and hides
   any it ignores.
5. **Checks.** The engine's and the plugin's tests, a Kit hit through `process()` equal to the
   reference, a turned control changing the next hit through the player
   (`plugins/mxm-model-drums/host-tests/tests/behaviour.rs`), `clap-validator` on both bundles, the cost
   probe; then the owner plays a kit of it.
6. **DOX**: the crate's and the plugin's `AGENTS.md`, the plans, the brief. *Since the split
   (2026-10-06):* the plans are in the read-only private archive; their history and measurements go
   in the `NOTES.md` beside each `AGENTS.md`.
