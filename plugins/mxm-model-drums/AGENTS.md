# AGENTS.md — plugins/mxm-model-drums

Parent: [`../AGENTS.md`](../AGENTS.md)

# Purpose

The nice-plug CLAP shell for `mxm-model-drums`: sixteen MIDI-addressed slots of realistic drums that
reach far past the real ones, each choosing a model from an append-only catalogue: the Ringing kick
(model 1), the TWF snare (model 4, "Snare" on the panel), the Damped kick (model 5) and Big Rusty's
kit (models 6–21: an open kick, two snares, four toms and nine cymbals, one control set; 22–60 its
articulations: three cymbals choked, the snare's sidestick, rimshot, rim click, mallet and brush, the
toms' mallets, rim clicks and brushes, the hi-hat half and a quarter open, its foot chick and splash and its
brushes, the rides' edges, mallets and brushes, the crashes' and china's mallets and brushes; each
named "Big Red …" on the panel, the owner's name for where they came from, 2026-10-21). **Only drum
sounds go in: a pedal's own noise does not** (its click, its return, the hi-hat's chick return; the
owner, 2026-10-22). The frozen surfaces are [`../../docs/briefs/mxm-model-drums.md`](../../docs/briefs/mxm-model-drums.md)'s
(signed by the owner on 2026-09-30); the version's plan is
`../../plans/plan-mxm-model-drums-plugin-v1.md` (`plans/plan-mxm-model-drums-plugin-v1.md` in the private archive).

**Status: built and bundled** (the plan's §4 steps 3–5). Release and debug bundles pass
`clap-validator` (35 passed, 0 failed, 9 skipped each; again with the kit, 2026-10-16); MXM Player discovers and plays it. A real
DAW and the owner's ear on a kit remain. The panel is each model's own: its control names, hover
text, readings and sound display (`editor.rs`'s `Panel`), in the same cards, rows of at most three
knobs so the smallest window holds whichever model a slot plays (a test holds it).

# Ownership

Owns `Cargo.toml`, `README.md`, `NOTES.md` (the reasoning and sources behind these rules), `control-map.json`, `presets/` and `src/` (no `LICENSE` of its own since the
split, 2026-10-06: the repository's root `LICENSE` covers it). It owns the permanent CLAP and parameter identity, parameter reading and smoothing, host
event translation and telemetry. The drums, the slot engine and the catalogue's behaviour belong to
[`../../crates/mxm-model-drums-dsp/AGENTS.md`](../../crates/mxm-model-drums-dsp/AGENTS.md).

- `src/lib.rs`: the shell — event translation into `mxm_part_routing`'s `EventGroup`, note ownership
  through its `PartState` with this plugin's laws (`NoteLaws`), the slots' patches, `process`, the audio
  layouts.
- `src/params.rs`: the 650 parameters, their IDs (`slot_ids`, `GLOBAL_IDS`) and text; the available
  models and their labels.
- `src/preset.rs`: `mxm-preset` integration; Init generated from the defaults, and the fifty factory
  kits compiled in from `presets/`, one JSON file a kit. `src/preset/kits.rs` (tests only): the kits'
  design, the generator that writes `presets/`, and their checks.
- `src/telemetry.rs`: peaks, the latched clip, the developer channel's requests, the tempo.
- `src/editor.rs`: the reflowing editor after the drum machine's — the cards as layout trees, the
  slot rows, the model's knobs and their route rows, the sound display, the kit-wide output row;
  `src/editor/binding.rs` re-exports the collection's one binding; `src/editor/tests.rs` its checks.
- `control-map.json`: Master and two kit LFOs, as the drum machine's; the per-slot controls mean
  different things per model and are not mapped.

# Local Contracts

## Identity and the parameter surface

- CLAP ID `dk.mxm.mxm-model-drums`; `bundler.toml`'s section agrees (a test holds it).
- **650 parameters, the brief's, permanent**: a slot's `model`, twenty general controls `c01`…`c20`
  (named `Control k` for the host, the model's names on the panel), `level`, `pan`, `mute`, `solo`,
  `choke_group`, `output`, `midi_channel`, and four routes `route<r>_{source,target,amount}`; kit-wide
  `master` and three LFOs' `rate`, `shape`, `sync`. Nested arrays add `_<slot>`. Never renumber, rename
  an ID or change a domain; later models add catalogue rows, not parameters.
- **The model domain is 0…255** over the fixed range, so a newly available model never remaps a stored
  one. Text accepts the labels, `Off` and decimal IDs; an unavailable ID reads `Unavailable <id>` and
  plays silence.
- **Init**: Big Rusty's kit, a model a slot on General MIDI's drum notes (`params::INIT_KIT`, the
  brief's Init assignments; the owner, 2026-10-16), each slot at its model's level in the factory
  kits that play it untouched (`params::INIT_DB`), every control at zero, routes Off, the hi-hats
  in choke group 1, nothing muted or reassigned (a test holds it). Activation builds its sixteen
  models side by side (`ModelLibrary::build`). `output_*` and `midi_channel_*` are instance settings presets never carry.

## Factory kits

- **Fifty kits on the models in the plugin** (the owner, 2026-10-25: "we need 50 presets base on the
  models that are in the plugin at this time"; no new models before the first release). All on
  General MIDI's drum map: 36 a kick, 38 a snare, 42, 44 and 46 hi-hats in every kit; six tom keys
  from four toms on their measured rest pitches; every hat in one choke group, a cymbal beside its
  choke in another.
- **Each kit is its own** (the owner, 2026-10-25: "They should be much more varied"): no two kits'
  kicks, and no two kits' snares, sound alike (`every_kit_has_its_own_kick_and_snare`); the moves
  are bold — whole fifths and octaves of Tune, Decay and Tone several times over, the synthesized
  kick and snare as booms, syndrums, timbales and marching drums.
- **The kick and the snare lead every kit** (the owner: "I would expect bass drum and snare to be
  dominant"). The levels are the **automix**'s, `level_the_kits` (the owner: "An automix function
  is useful"): each key alone on a loudness meter (ITU-R BS.1770's momentary loudness), put at its
  role's place under the kick and the snare as mixing guides place it (`role_lu`), plus the kit's
  lean (`Mix`), with no key's hardest hit past −1 dBFS; a kick or snare that cannot reach its place
  takes the whole kit down with it. Never set a level by hand: run the automix. The sources and the
  measurements are in [`NOTES.md`](NOTES.md).
- **The design is `src/preset/kits.rs`, the files are its output.** A key names its model, its
  pan and the controls it moves by the panel's names and units. Change a kit there, run
  `level_the_kits`, then the ignored `write_the_factory_kits`; `the_shipped_kits_are_their_designs`
  fails until the files match, `every_key_sits_at_its_place_in_the_mix` until the levels do.
- **No setting is dead**: every move is heard on its own, and a control its model ignores is
  refused (it is hidden from the panel, below).

## Reading the parameters

- **A slot's sound is read at its strike.** At an event offset the shell reads every slot's twenty
  controls (unsmoothed: a hit takes the value in force) and the keyboard's pitch — a claimed channel's
  key about note 60, the bend at ±2 semitones, the note's own tuning — and the engine strikes with
  them. A bend or tuning that arrives while a drum rings reaches its next hit (a v1 limit, the engine's).
- Level, Pan, the route amounts, Master and the LFO rates are smoothed every sample; the model, the
  choke group, the routes' sources and targets, Mute, Solo and each slot's Output are read once an
  internal block (the host's values do not move inside a callback: no sample-accurate automation).
- Mute and Solo reach the engine as a Level of zero; Mute wins.

## Interface

- **The brief's cards, in paging order:** Slots 1–8, Slots 9–16, LFOs, Model (the selector and the
  sound display), Strike (Tune, Attack, Click, Pitch drop, Pitch decay, Velocity), Waveforms (Body,
  Skin, Ring and a decay each), Noise (Noise, Noise decay), Envelopes & tone (Decay, Tone), Output
  (Level, Pan, Output, All slots, Choke group, MIDI channel). The app bar: presets, the meter,
  Master, zoom, theme. One page at the opening size.
- **The panel names a control by the model; the host by its number.** A knob paints the model's name
  and reads in the model's own unit — semitones, decibels, times the reference — from
  `ringing_kick::reading`, the mapping itself, so a reading cannot drift from the sound. Typed entry
  and the host read the parameter's general percentage (a v1 limit: typing "+12 st" is not parsed).
- **A control the slot's model ignores is hidden** (the owner, 2026-10-25: "Unused parameters
  should be hidden"): its knob and its route rows, and a card left with no knob (the kit's Noise).
  What a model ignores is the DSP's measured `Model::ignores`; `editor::shows` reads it, and the
  page's items are the cards shown (`shown_cards`), keyed by their place in `TITLES`.
  **A frame reads the slot's model once** and lists and builds the page from that one reading
  (`items_for`, `card`): a preset changes it from another thread mid-frame, and two readings
  listed one page and built another, a crash (2026-10-25). Held by
  `a_preset_changing_the_models_never_breaks_the_open_editor`.
- **A slot whose model this build does not play keeps the kick's cards, disabled**: a card's
  identity never depends on the slot. Its row and the Model selector name it (`Off`,
  `Unavailable <id>`), shown but never offered.
- **Routes are rows under the knob they move**, over the four route slots. A knob's `modulate` menu
  offers the sources not yet on it while a route slot is free; choosing one takes a free slot — one
  already aimed at that knob first, so a source added back keeps its depth — writing its source,
  target and (for a slot aimed elsewhere) a zero depth in one bracketed gesture. A row's remove
  switches its source off: one write, the depth kept. The rows follow the collection's route stack
  (`mxm_modulation_params::ui`), which draws one fixed pair per source and so cannot draw a slot.
- **The sound display** strikes a copy of one Ringing kick built once per process (its tables and
  filter take a moment) at the slot's controls on a 1/64 grid, velocity 0.82, and keeps the last
  eight drawings.
- **Model notes are the Model selector's hover text**, as the drum machine's (the owner's rule of
  2026-09-27: no help text on the panel), not the brief's §5 disclosure; and the brief's Noise card
  names a Character the kick does not have, so it is not drawn. Both recorded in the plan.
- The opening size (`editor::REFERENCE`, Init's kit panel) is measured by the hug check; the minimum (444 × 320) is the drum
  machine's, which the widest-card and bar checks hold.

## Events

As `mxm-drum-machine`'s, which the brief adopts: one event group per sample offset; CC120 panic
dominates; a same-offset choke removes the NoteOns it matches; an owner's events are reduced, not
replayed; one strike per slot, the winner by key, velocity, note ID and channel, at its own velocity;
a local-event flood keeps only what no host order can change; a NoteOn flood is panic.

## Realtime

- No allocation, locks, formatting, logging, I/O or blocking in `process()`; the debug bundle's
  allocation guard holds it under `clap-validator`.
- `activate` accepts 1 kHz and up, the drum machine's floor and the engine's: the kick's filters
  clamp below Nyquist, and the validator's rate sweep starts at 1 kHz. `activate` installs every
  slot's model at once (`Engine::prepare`), never `process`.
- **Models are built on the plugin's own builder thread** (`BuilderThread`, a 16 MB stack, polling
  every 5 ms): `process` asks for a slot's new model, installs what arrives and gives back what it
  displaced through three `rtrb` queues, allocating nothing; until a model arrives its slot plays
  the one it has. Never on the host's background thread: a kit change builds for seconds, and a host
  that unloads the plugin after destroying it crashed in the build (`clap-validator`'s parameter
  fuzz, 0xc0000005, 2026-10-16); the plugin's drop stops and joins its thread.
- Event groups use fixed arrays and are built only at samples with events; buffers are processed in
  internal blocks of 64 samples.
- `ProcessStatus::Tail` is returned while any slot rings, otherwise `Normal`.
- **Subnormals are flushed to zero around every process call** (nice-plug's
  `unsafe_flush_denormals`, the host's setting restored after; 2026-10-25): a voice's fading
  envelopes and filters reached them, each costing the processor many times a normal number; the
  synthesized kick ran 221 → 151 ns a sample. Offline renders (the DSP's examples and tools, the
  kits' checks) run without it.

# Work Guidance

- Keep maker, library and model names out of labels, presets and parameter values; the research
  mapping lives in the plans (in the private archive).
- A new model is a catalogue row in the DSP crate and an `AVAILABLE_MODELS` entry here, never a new
  parameter; its whole route is [`../../docs/adding-a-drum-model.md`](../../docs/adding-a-drum-model.md).

# Verification

```bash
cargo test -p mxm-model-drums
cargo clippy -p mxm-model-drums --all-targets
cargo xtask bundle mxm-model-drums --release
clap-validator validate target/bundled/mxm-model-drums.clap
cargo test -p mxm-model-drums-host-tests --test behaviour
```

The factory kits rendered, on purpose (a model's build is slow in a debug build): every key sounds
and none clips, no two kits alike, every kit its own kick and snare, every key at its place in the
mix, every setting heard:
`cargo test --release -p mxm-model-drums --lib preset::kits::every_ -- --ignored`.

Review pictures of the page, light and dark:
`MXM_PICTURES=after cargo test -p mxm-model-drums --lib tree_pictures -- --ignored`, written to
`target/layout-tree/mxm-model-drums/after/`.

The editor carries the collection's standard checks (`mxm_plugin_test::paging_checks`,
`mxm_plugin_test::keyboard_checks`, `mxm_plugin_test::tree_checks`): the opening size hugged, the bar in the minimum
window, every page fitting at five sizes and both scales, the widest card at the minimum, no overlap,
no text clipped with every route present, the keyboard cursor reaching and operating every drawn
parameter in every slot (a route's target and the controls a slot's model hides are drawn by no
control), and the tree checks on every card shown in every state (Init, the ringing kick's every
card, every route present, four routes on one knob, LFOs synced, slot 16, an unavailable model). Its own: the route slots' add and remove, what a knob offers, the kit-wide
output row, the readings, the sound display following the controls, the selection's geometry.

The shell's tests hold the 650 IDs complete and unique, Init, model and target text, presets pairing every
host parameter with its own ID, the event rules (same-offset velocities in any order, the claimed
channel's pitch about note 60 with bend and tuning, choke after release, panic, both saturation
policies), both audio layouts and stereo fold-down, Mute and Solo, and the plugin's own `process()`:
each slot on exactly its port, a Kit hit equal to the reference kick through the pan law's centre, and
Master, Mute and Solo on the slot ports.

# Child DOX Index

No child AGENTS.md files. This document covers the plugin.
