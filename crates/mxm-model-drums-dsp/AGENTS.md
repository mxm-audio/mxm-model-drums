# AGENTS.md — mxm-model-drums-dsp

Parent: [`../../AGENTS.md`](../../AGENTS.md)

# Purpose

Framework-free DSP for `mxm-model-drums`, the collection's realistic acoustic drum and percussion
instrument: realism is the goal, physical modelling one of its tools (the owner, 2026-09-29).
Product contract: `plans/plan-mxm-model-drums.md`; first version: `plans/plan-mxm-model-drums-plugin-v1.md`
(both in the private archive); frozen surfaces: [`../../docs/briefs/mxm-model-drums.md`](../../docs/briefs/mxm-model-drums.md).

- **Status:** the sixteen-slot engine (`engine.rs`) plays fifty-eight models: the Ringing kick,
  the TWF snare, the Damped kick and Big Rusty's kit (models 6–21, `kit.rs`; 22–60 its articulations,
  the brief's Appendix A). Beside them the P1a spike's physical membrane voice and three reference
  instruments, reserved in the catalogue (IDs 2 and 3) and silent until their controls are mapped.
- **Runtime dependencies:** `mxm-modulation` (the standard's source laws and its amplitude law),
  `mxm-part-routing` (the outputs), `mxm-rng` (the generators), `mxm-dsp` (the finite guard) and
  `mxm-drum-engine` (the frames, the LFO and the trigger group both drum engines share), all framework-free, and `mxm-twf-voice`, the TWF voice (below). No GUI or plugin-framework types.
- **Method:** `research:physical-modelling/physical-modelling-synthesis.md`, `drum-membranes.md` and
  `snare-wires.md`. **No existing physical-modelling implementation was opened, and none may be**
  (`research:physical-modelling/AGENTS.md`, *Don't open existing implementations*).
- The synthesis technique, described: [`../../docs/drum-synthesis.md`](../../docs/drum-synthesis.md).
  A new model's route, from a recording to a slot, as the Ringing kick took it:
  [`../../docs/adding-a-drum-model.md`](../../docs/adding-a-drum-model.md).

Sources and status in full: [NOTES.md § Status and sources](NOTES.md#status-and-sources).

# Ownership

One line each; what every module and example holds, and the costs measured, is in
[NOTES.md § Modules and examples in full](NOTES.md#modules-and-examples-in-full).

- Physical voice: `src/bessel.rs` (Bessel functions and zeros, for building membranes and cavities
  only), `src/membrane.rs`, `src/head.rs`, `src/striker.rs` (Hunt–Crossley), `src/residual.rs`,
  `src/wires.rs`, `src/cavity.rs`, `src/drum.rs` (the voice, microphone, parking and reset), and
  `src/reference.rs` (the reference instruments, every value marked measured-from, calibrated or chosen).
- `synth_kick` (in `src/lib.rs`), the TWF voice: **since 2026-11-09 the library `mxm-twf-voice`**
  ([mxm-audio/mxm-twf-voice](https://github.com/mxm-audio/mxm-twf-voice)), lifted with its history so that mxm-twf-synth plays it too,
  and re-exported here, so that no drum code changed (the owner: "It is ok to make some crates for
  shared code"). A change to it goes through that repository, whose `AGENTS.md` holds that **no
  consumer pays for another's features, in sound or in CPU**: every model here bit-identical
  (`tests/voice_fingerprint.rs`) and no costlier (`model_drums_synth_kick_cost`,
  `model_drums_engine_cost`), before and after. The voice: the synthesized kick, built as separate sections (body, second oscillator,
  partials, click, noise bodies, the owner's **tables** and **animated filter**, whose law holds a
  snare's **wires**, and a cymbal's **metal**, `Metal`: bands of partials over a noise floor, a set
  for each layer read, and a sizzle cymbal's **rattle**, `Rattle`: its top bands kicked up at
  random and falling back, drawn anew each strike; off at rate 0, a render without it bit-identical). The mix is the sum of the sections rendered alone, which a test holds; internal
  complexity is free, the editor is what stays small (the owner, 2026-09-29). `Controls::apply` is a
  pure function; the hard strike is the preset exactly. The tables are built off the audio thread
  and shared (`Arc`). **A feature added for another drum is off in the Ringing kick and leaves its
  renders bit-identical** (the wires, `fresh_noise`, the fourth table, a table's swell, the middle
  strike): render its layers with the fit's `render` before and after and compare the files.
- The models, each `controls` (the slot's twenty general controls), `reading` (what the panel reads)
  and `reference()`, an approved patch's export: `src/ringing_kick.rs` (model 1, tuned; 17–20
  unused), `src/twf_snare.rs` (model 4, built; new noise every strike), `src/damped_kick.rs` (model
  5, built, its soft and middle strikes set by ear; 18–20 unused), and `src/kit.rs` with `src/kit/`
  (models 6–60, Big Rusty's kit and its articulations, one control set; each module the fit's
  `export-spec` of an approved patch in `target/approved/`, its metal and partials exactly; **each soft and middle reading at its takes' level against the hard's before it ships**, which the review page cannot hear, as it matches every row's loudness: `docs/hand-tuning-a-drum.md`, "Levels between the strengths"). What they share: `src/model.rs`.
- `src/engine.rs`: the sixteen-slot engine after `mxm-drum-machine-dsp`'s: trigger and choke groups,
  two voices a slot of a model that restarts (a retrigger's cut ring fades over 5 ms), `RING_VOICES` of one
  that rings on (the kit: a hit quieter than the ring added to it, the older rings faded once a
  newer one past its 0.1 s attack is 3 dB louder than them together, the quietest let go when all
  ring; `Model::rings_on`), the china's choke its cymbal's patch under a hand (`Model::grab`, two
  falls; the crashes' are built from their own chokes), a hi-hat ringing open (open, half open, its
  foot splash, brushed open) its choke group closes falling as the closed hat damps (`Model::close`;
  any other ring a group cuts fades over 5 ms), a sound recorded at one strength played at that strength's tone, velocity its level
  (`Model::struck_at`), three kit LFOs, four routes a slot, the outputs through `mxm-part-routing`. Model IDs are the brief's; `MODELS` lists
  the available ones, and an unavailable one is silence. **Each lists the panel's controls it
  ignores** (`Model::ignores`, by `kit::VELOCITY`, `PITCH_DROP`, `PITCH_DECAY` and `NOISE`), which
  the panel hides (the owner, 2026-10-25: "Unused parameters should be hidden"): measured, held by
  the ignored `tests/engine.rs` `a_model_ignores_exactly_the_controls_it_lists` (each control
  moved alone at four strengths renders sample for sample as zero, or differs, as listed). A new
  model's list comes from that check's failure. **A model is built when a slot asks for it**
  (`plans/plan-synth-snare.md` §5): a `ModelLibrary` builds each once, its tables shared, and lets go
  of one no slot plays; offline the engine builds in place, and a realtime host takes the library
  and hands voices over (`wanting`, `install`, `spare`).
- `src/capture.rs`: Resample, as `mxm-drum-machine-dsp`'s `capture` (2026-10-26): every slot
  rendered to a one-shot with a library the caller hands over (normally a clone of the plugin's,
  its tables shared), and the reader a frozen slot plays it through, Tune as a playback rate and
  Decay shortening; a ringing drum frozen rings as many hits as live (`RING_VOICES`). The engine
  holds the kit (`Engine::set_captures`); installing or taking one away cuts every slot's sound. Its named losses (a frozen hit's tone is the capture's, its velocity only
  its level by the model's law; a choke group's cut fades it over the de-click) are in its module
  documentation.
- `src/lib.rs`: the slot count and the Kit notes (36–51).
- Tests: `tests/physics.rs` (the plan's §8 physics-sanity row), `tests/engine.rs`, `tests/synth_kick.rs`;
  `tests/kit_stress.rs` and `tests/kit_stack.rs` (`--ignored`, release: the kit under random controls,
  and the stack a kit model needs to build and strike).
- Examples: `model_drums_synth_kick_cost.rs` and `model_drums_engine_cost.rs` (costs);
  `model_drums_p1a.rs`; the sweeps and probes; `model_drums_glide_check.rs`;
  `model_drums_kick_fit.rs` (the kick's corpus fit); `model_drums_kick_synth_fit.rs` (the
  synthesized kick's fit, `export` and `reference`, `analyse`; `build`, `judge` and `shipped`).
- `examples/kick_fit/mod.rs`: the kick fits' shared machinery, included by each fit with `#[path]`.
  A change here must leave the physical fit's renders, pages and seeded searches byte-identical, or
  say what it changes. It never holds a `main.rs`, which would make it an example of its own.
- `examples/twf_build/mod.rs`: the synth fit's `build`, a TWF patch from a drum's layers with no
  hand step (`plans/plan-synth-snare.md` §3), included by it with `#[path]`; no `main.rs` either.
  `analyse` shares its line reading and filter fit and must read the same patch as before. Its step
  method tries the next settings ahead on the machine's cores (`steps_ahead`) and must keep
  `step_search`'s result exactly: a build at `--ahead 1` and at the default writes the same patch.
  `metal.rs` beside it is the cymbal route (`--metal yes`), Big Rusty's drums' too: every layer
  read, and what is read held out of the step method ([`modelling-a-cymbal.md`](../../docs/modelling-a-cymbal.md)).
  `stems.rs`: the fit's `stems`, each layer's parts rendered alone beside the whole (they sum to
  it), sharing the whole's metal tables (`SynthKick::sharing_metal`). `solve.rs`: the twf-resolver, the fit's
  `solve` and `build --metal yes --solve yes`, the build's levels fitted on its parts against its takes under
  the hand's rules (its module comment), `edits.txt` beside the patch. A sound recorded at one or
  two strengths builds from its loudest layer as the hardest.
- `tools/drum_gate.py`: the checks a drum passes before the owner's review page, the part of the
  drum each failure comes from, and the page: a title, the drum menu and each hit, its pictures
  collapsed under it (the owner, 2026-10-16). `tools/drum_kit.py`: a kit's drums built and gated
  one at a time at low priority, the passing ones put on the page. `tools/drum_hand.py`:
  hand-tuning, a build's patch varied by named edits and the readings that show what each did, model
  against take on every layer ([`hand-tuning-a-drum.md`](../../docs/hand-tuning-a-drum.md)).
  `tools/drum_hiss.py`: a build's ring cut where its take sits at its noise floor, band by band, as
  the gate reads the hiss; `--keep` leaves the readings of approved strengths as heard. A sizzle's
  rattle is read by `drum_gate.rattle` (`drum_hand.py rattle`) and set with `rattle:SLOT=R,J,T`.
  `tools/drum_cells.py`: `notes`, the owner's notes as checks (`tools/drum_notes.tsv`: one strength,
  one measure, one window and band each, read on the version he heard and the one he approved), and
  `solve`, the Python solve he heard, the reference `solve.rs` ports.
  `tools/drum_screen.py`: the listener's screen (`listen screen`, mxm-tools) over a site's hits,
  for a model obviously unlike its take: A-weighted third octaves every 5 ms, each take's noise
  taken out (Big Rusty's where it first holds still, the file's gain read from its end's dither),
  the share 10 dB off, its largest patch and the tail, against two takes' own difference.

# Local Contracts

Each rule's revision, measurement and reason: [NOTES.md § Laws, measurements and their history](NOTES.md#laws-measurements-and-their-history).

## Constants and laws

- **Every constant is labelled for what it is.** In a reference instrument it is *measured-from*
  (cited), *calibrated* (the measured quantity named) or *chosen*. In a law it is *published*, with
  the research section, or *derived*, with the derivation in the module's doc comment. No kick drum
  was measured, so the kick's values are chosen. Which laws are published, derived or a chosen
  stand-in: [NOTES.md § Labelling](NOTES.md#labelling-and-the-laws-used).
- **The laws the kick's fine-tuning found are each off in the references**, so every render before
  them is bit-identical, and each has its test: `DrumSpec::residual_muffled`, `implicit_contact`,
  `residual_steep_input`, the port's resonator, `air_loss_s`, `shell_fill`, the pillow that lets go,
  `direct_share` (1 in the references) and `mic_low_cut_hz`
  ([NOTES.md § Pillows and the kick's laws](NOTES.md#pillows-and-the-laws-the-kicks-fine-tuning-found)).
- **A pillow damps by mode shape** (`HeadSetup::muffle_spread`; a share of 1 is the uniform muffle,
  bit-identical) and adds its mass the same way (`HeadSetup::muffle_mass`, 0 in the references).
- **Two heads may radiate together** (`DrumSpec::mutual_radiation`, 0 in the references): symmetric
  and never more than the heads' own, so the pair stays passive (`tests/physics.rs` holds both).
- **The model keeps its full band; brightness a user can EQ away is not cut** (the owner, revision
  21). Fix what an EQ cannot: the physics, the timing, the balance between parts.

## Listening points and fits

- **A listening point is a label of the recording, and it sets signs, not only distances.** Heads
  count inward as positive; `mic_inside`, `batter_mix` and `resonant_mix` set the signs. The
  defaults (`batter_mix` 1, `mic_inside` false) are bit-identical to the outside sign. A fit matches
  each listening point's sign to its takes' first swing.
- **The kick's corpus fit is judged by the listener** (`compare_to_set` against each layer's real
  takes): only a difference beyond the takes' own spread counts, as `8·ln(1 + u/8)` thresholds; the
  late high frequencies count one way (kit bleed only adds). Renders are matched to the takes' body
  loudness ([NOTES.md § Listening points](NOTES.md#listening-points-and-the-kicks-corpus-fit)).
- **One drum recorded in several sessions is fitted as one drum** (`--drum a+b`): every setting
  shared except each session's pillow, velocities and microphones.

## Order of operations within a sample

Why each, and what broke: [NOTES.md § The order of forces](NOTES.md#the-order-of-forces-the-glide-the-microphone-radiation-and-the-cavity).

- **A force that depends on both heads' positions is read after their free motion**: both heads
  `rotate`, the shell's air force is read from where they stand, then every force is applied with
  `kick` (`a_long_ringing_pair_of_heads_does_not_gain_energy`).
- **The wires' contact is read between the free motion and the kick**: heads `rotate`, wire groups
  `drift`, then `Wires::step` reads and kicks both. The stick's contact keeps its one-sample delay.
- **The cavity modes follow the same drift, one pressure, kick order** (`cavity.rs`); their own
  damping is chosen at 0.2 %.
- **The glide keeps each mode's action** (E/ω), capped at an octave (`GLIDE_MAX_RATIO`).

## Stability and the strike

- **The wires' late contact is kept inside its stability limit**: stiffness may reach half of
  4·m_eff/dt², then the law continues as a straight line
  (`wires_under_a_slack_resonant_head_stay_bounded`). The SAV scheme (`research:physical-modelling/snare-wires.md`
  §7.5) remains the full answer.
- **The wires' buzz follows what they do now**: each landing after a flight of at least 0.5 ms drives
  it by impact speed; **a return counts only after a real flight** of at least 0.5 ms (`wires.rs`).
  `resting_wires_keep_slapping_after_gapped_ones_stop`, `preloaded_wires_come_to_rest`.
- **The microphone hears each mode through one complex weight** (the retarded Rayleigh integral with
  its gradient share). **Every mode radiates** its exact baffled radiation
  (`head::tests::modal_radiation_meets_the_small_piston`). **The forces' direct share of the heard
  acceleration is low-passed at the top explicit mode.**
- **The stick's contact is calibrated at `mode_ratio_limit` 9.** Recalibrate the contact patch before
  raising it.
- **A strike meets the head where it is**: the striker reads the head's current displacement and
  velocity, so a re-strike, a roll or a moved strike point behave physically (`tests/physics.rs`); a
  strike's reported contact is its span, re-contacts included.

## The Ringing kick, the engine and realtime

- **The Ringing kick's reference is tuned, and approved to ship.** It changes only by the fit tool's
  `export` from a patch the owner has approved, and its `reference` mode must then show the function
  within −100 dB of the patch at every velocity. Its values are six figures of the patch, kept as
  tuned (the tables' Q is the patch's 0.7071, not 1/√2). `OUTPUT_TRIM` is measured: the hardest
  strike at zero alone peaks at −1 dBFS ([NOTES.md § The Ringing kick](NOTES.md#the-ringing-kick-and-the-engine)).
- **The engine's realtime shape.** `Engine::new`, `set_sample_rate`, `prepare` and a
  `ModelLibrary`'s builds allocate and run where the host allows, never in `process`. Once its
  library is taken, `trigger_group`, `choke`, `process_routed`, `rest`, `reset`, `wanting`,
  `install` and `spare` allocate and free nothing: displaced voices come back to be freed elsewhere. **A strike
  copies no patch onto the stack** (`Controls::apply_to`, the voice's own working copies): a patch
  with metal is 11 kB and a voice 55 kB, and a host's audio thread may be small (2026-10-16). A silent slot is not rendered, routed or metered (the owner, 2026-09-30); LFO values
  are worked out only where read, their phases move every sample. The slots live on the heap.
- **A silent engine rests** (2026-11-04, [NOTES.md § Speed work](NOTES.md#speed-work)): while no
  slot sounds, `Engine::rest` makes a stretch of silence at once, each slot taking its patch's
  model and the LFOs free-running sample by sample, as rendering it would
  (`tests/engine.rs` `a_silent_engine_rests_as_it_renders`, live and frozen). A state a silent
  sample comes to move joins `rest` in the same change.
- **Realtime shape, even as a spike:** `MembraneDrum::new` allocates and evaluates Bessel functions,
  so it is never called on an audio thread. `tick`, `strike` and `set_strike_point` allocate nothing.
  A drum parks at exact zeros once its output and every mode's bound fall below the park level, and
  costs nothing while parked.
- **The physical voice's recursion is `f64`; the synthesized voice's samples are `f32`** (the
  owner, 2026-10-25, of the CPU: single precision "in its own commit so I can see if it makes a
  difference"): its filters, table reads, noise, sines and sums. Its patch, the strike's
  arithmetic, its phases and tables' places, and **every slow fall** (the envelopes' stages, the
  metal's level curves, the rattle's sum) stay `f64`: a fall's step a sample is too near 1 for
  single, and rounded it moved a cymbal's tail up to −53 dB from the double render. The output is
  `f32`. Measured: [NOTES.md § Speed work](NOTES.md#speed-work).
- **Speed work leaves every render bit-identical.** A layout change keeps each sum's terms and their
  order; a sum is never split or reassociated. Check by rendering the reference kick and snare and a
  fine-tuning row before and after and comparing the files byte for byte, and time it with
  subnormals flushed, as the plugin runs (unflushed, a voice can read twice its cost). Anything that changes the
  output, such as fewer cavity modes, is a model change ([NOTES.md § Speed work](NOTES.md#speed-work)).

# Work Guidance

The owner's words and the reasons: [NOTES.md § Fine-tuning a drum](NOTES.md#fine-tuning-a-drum-in-full).

- **Making a drum sound real is fine-tuning, by [`docs/drum-model-fitting.md`](https://github.com/mxm-audio/mxm-drum-machine/blob/main/docs/drum-model-fitting.md)
  §7, not fitting** (the owner, 2026-09-25). A corpus fit's score is not a verdict on the sound. Work
  §5's order: onset, sweep and rest pitch, decay, balance; read the owner's phrases through §7's tables.
  **The build drafts and solves its levels, the gate checks, the hand tunes what is left** (the
  owner, 2026-10-13: "Perhaps the automated way is the wrong way to go?", agreed; 2026-10-22, on the
  solve: "It has improved immensely"). The build reads a first draft from the recordings and, with
  `--solve yes` (`drum_kit.py`'s default), its twf-resolver fits the levels a hand moved over and
  over on its parts, from the levels as read;
  `tools/drum_gate.py` catches gross faults; the strike's shape, the glides and the taste are tuned
  by hand, one change at a time against the recording, and where it is taste the owner hears two or
  three variants side by side: [`docs/hand-tuning-a-drum.md`](../../docs/hand-tuning-a-drum.md),
  with `tools/drum_hand.py`. Measure and test where the owner listens, not whole drums (2026-10-22:
  "Is it possible to make the measurements and test more targeted"): a change to a tool is read on
  `drum_cells.py notes` and on the parts' prediction against a render. **A new method, tool change
  or build goes first on a select set** (what it is meant to fix and a control or two), and only if
  that passes to the other sounds, one at a time, each result read before the next (the owner,
  2026-10-24: "so bad results can be checked earlier and a new direction can be tried").
  **Each method and finding is written there as it is found** (the owner, 2026-10-14: "remember to
  write all these methods and findings down"). **Every step tried on a drum is logged** (the owner,
  2026-10-23): a folder per drum, `target/hand/<drum>/` (its versions `v1`, `v2`, …, its
  `log.md`, its `readings/<day>/`; each day's shared work in `target/hand/days/<day>/`), each version's
  `version.txt` naming its parent, edits and reason (`drum_hand.py patch|stretch --why` writes both),
  then what each read and whether it was kept, and the tries on a render that made no version
  (the guide's loop, step 1). Its rules, from Big Rusty's kit (approved
  2026-10-16): read an attack note as waveforms and half cycles, and a tail note as texture, before
  band levels; after changing a loud part, read every band and layer (the page matches loudness);
  one mode of the drum is one part of the model, or parts whose phases are set; no tick where the
  take is silent; check a measure against a picture before trusting it. Why: [NOTES.md §
  Fine-tuning a drum](NOTES.md#fine-tuning-a-drum-in-full).
- **Nothing approved is touched** (the owner, 2026-10-22: "You intend to overwrite already approved
  drum models? That would be an insanely bad idea."): `target/approved/`, the exported models, the
  plugin and his approved rows are read only, a yardstick; a tool's test renders them elsewhere.
- **Heavy runs one at a time, at low priority, not through a queue** (the owner, 2026-10-25: "dont
  use the queue, just only run one thing at a time with low priority"; 2026-10-22: "so we dont
  oversaturate the CPU, but do your other work apart from that"): `cmd /c start "" /low /b /wait
  bash <job.sh>` runs a job and every process it starts at idle priority, its script and log in
  `target/hand/jobs/`. While it runs, read and plan the other open notes.
- **Run the listener first** (`listen site <site>`, `listen compare --set`; mxm-tools'
  `crates/mxm-listening`) and read its reports before asking the owner what a sound does, and before
  a page goes to them.
- Serve the comparison site in the guide's §2 format with `ab_serve.py`, and run `ab_resonance.py`
  and `ab_residuals.py` before the owner listens (all three in mxm-drum-machine's
  `crates/mxm-drum-machine-dsp/tools/`). On a model-drums site, call `ab_residuals.py`'s
  `check` with the site's own rest-pitch table (it otherwise takes drum-machine pitches).
- Measure with mxm-drum-machine's `docs/drum-model-fitting.md` tools, not with local metrics. Realism targets are
  research-only acoustic references. **Only the kick** is also measured beside the 909 bass drum,
  and only for impact; no other drum is compared with a 909. The drum-machine models
  (`plans/plan-drum-machine-models.md`: the 808 and 909 cymbals, the 909 bass drum) are measured
  against their own machine's recordings at their hardest; their softer strikes are a rule derived
  from the approved models (the owner, 2026-10-25).
- **Good enough in a mix is the bar** (the owner, 2026-09-27): stop at differences near the owner's
  thresholds rather than chasing them.
- **Owner listening is the last gate, not a tuning loop** (the owner, 2026-09-24): bring a render only
  when the tools show it inside the reference ranges on the attack, the ring's spectral shape over
  time, and the change from soft to hard.
- **Measure and model every strike, not only the loudest** (the owner, 2026-10-11): read each layer,
  and check each against its own takes. **A drum reaches the owner's page only through
  `tools/drum_gate.py`** (the owner, 2026-10-12: "Why do you only find out when I tell you?", "Cant
  you make a script to go through for each drum that guides you through it?"): every check, each
  against two of the drum's own takes, a verdict per hit, and the pictures it lists looked at (each a
  `LOOK:` line, which the workspace's hook holds a turn on until read; the owner, 2026-11-09), **and
  `tools/drum_screen.py`, which no hit on the page may fail** (the owner, 2026-10-22: "Some of the
  sounds you make me evaluate/compare are very obviously different from the originals"). **A hit
  the gate fails stays off the page**, never overridden (the owner, 2026-10-23); a failure the
  take itself contradicts is the gate's to mend, with that measurement. **The original recording
  is the standard, its noise aside, never a model approved before** (the owner, 2026-10-23: "the
  approved ones are not the gold standard. The original one is."): no threshold is set so an
  approved model passes, and one a check flags is looked at again. A
  note that comes back means a measure is blind: add the one that shows it to the gate
  ([`modelling-a-cymbal.md`](../../docs/modelling-a-cymbal.md)).
- **A fix goes on the rows the owner marked, never beside them** (the owner, 2026-10-18: "I said a
  voice needs work and then you added a new model of that voice and left the defective one on the
  page too?"): publish it under the drum's page name or `drum_gate.py --ids` of his rows, then
  `ab_review.py refresh`, so they read "Changed after your note" with his notes; the version
  replaced, and any rows it had beyond them, leave the page. **An approved row leaves the page**
  (the owner, 2026-10-19: "remove the approved ones from the page"), its audio kept beside the site
  for the export's match; the page's `notes.html` says what is left.
- **Fit calibrations across the corpus, not one drum** (the plan's §4.9). Shared physics constants
  (radiation, glide constant, loss law, cascade) take one value per drum type; each recording gets
  only its own physical settings (tunings, damping, head thickness, strike point, microphone, depth,
  and a kick's beater). A layer's velocity comes from its takes' loudness (`--map-velocity`). Check a
  value on held-out drums before it lands in `reference.rs`. A constant that has to move from drum to
  drum is missing physics, not a setting. A listening point is never absorbed into the drum's settings.
- Record each P1a measurement in the plan's revision table, not here. *Since the split
  (2026-10-06):* the plan is in the read-only private archive; a new measurement goes in NOTES.md.
  The snare's and the TWF build's go in `plans/plan-synth-snare.md`'s revision table.
- **The TWF build is judged against the hand-tuned kick**: `shipped` writes the Ringing kick's
  reference as a patch and `judge` reads both by one ruler (each layer's established differences).

# Verification

```bash
cargo test -p mxm-model-drums-dsp
cargo +1.87.0 test -p mxm-model-drums-dsp
cargo test -p mxm-model-drums-dsp --release --test voice_fingerprint -- --ignored   # every model through the TWF voice, Windows' bits
cargo run -p mxm-model-drums-dsp --release --example model_drums_p1a
cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_fit -- <local manifest.tsv> baseline|fit
cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_synth_fit -- <local manifest.tsv> reference --drum virtuosity --from-fit <patch>
cargo run -p mxm-model-drums-dsp --release --example model_drums_kick_synth_fit -- <local manifest.tsv> build --drum virtuosity --out <dir>
```

The kick fit's manifest is local and never committed: it names research-only recordings (one hit per
line, `drum`, listening point, layer, take, channel, path).

# Child DOX Index

No child AGENTS.md files.
