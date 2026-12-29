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
(signed by the owner on 2026-09-30).

**Status: built and bundled.** Release and debug bundles passed
`clap-validator` (35 passed, 0 failed, 9 skipped each; again with the kit, 2026-10-16). Since then
two tests time out at 45 s, each on the build before the day that found it too:
`process-varying-sample-rates` (2026-10-26, [NOTES.md § Resample](NOTES.md#resample-2026-10-26))
and `param-fuzz-basic` (2026-11-04, [NOTES.md](NOTES.md#a-silent-kit-rests-2026-11-04)); all
else passes (36 passed, 2 failed, 6 skipped, 2026-11-05), preset discovery with the validator's
patched build on Windows ([known issue](https://github.com/mxm-audio/mxm-kit/blob/main/docs/known-issues.md#clap-validator-refuses-every-windows-preset-folder-as-not-absolute)).
MXM Player discovers and plays it. A real
DAW and the owner's ear on a kit remain. The panel is each model's own: its control names, hover
text, readings and waveform (`editor.rs`'s `Panel`), in the same cards, rows of at most three
knobs so the smallest window holds whichever model a slot plays (a test holds it).

# Ownership

Owns `Cargo.toml`, `README.md`, `NOTES.md` (the reasoning and sources behind these rules), `control-map.json`, `presets/` and `src/` (no `LICENSE` of its own since the
split, 2026-10-06: the repository's root `LICENSE` covers it). It owns the permanent CLAP and parameter identity, parameter reading and smoothing, host
event translation and telemetry. The drums, the slot engine and the catalogue's behaviour belong to
[`../../crates/mxm-model-drums-dsp/AGENTS.md`](../../crates/mxm-model-drums-dsp/AGENTS.md).

- `src/lib.rs`: the shell — event translation into `mxm_part_routing`'s `EventGroup`, note ownership
  through its `PartState` with this plugin's laws (`NoteLaws`), the slots' patches, `process`, the audio
  layouts.
- `src/params.rs`: the 651 parameters, their IDs (`slot_ids`, `GLOBAL_IDS`) and text; the available
  models, their labels and their kinds (`made_up_names`).
- `src/outputs.rs`: which outputs the slots are routed to, for the host (mxm-drum-shell's
  `outputs`, the MXM CLAP extension `dk.mxm.outputs-in-use/1` and VST3 interface `IOutputsInUse`,
  one source for both; the owner, 2026-11-19 and 2026-11-20), so a host can give a slot on its own
  output a track.
- **What it shares with mxm-drum-machine is mxm-kit's `mxm-drum-shell`** (2026-10-26): the slot
  names' rules and the host's note names, Resample's capture thread, bank and state machine, the
  pack's writer, the signals, and the editor's Resample, Export, name box and Kit card cell. Here
  are what only
  this instrument knows: `src/slot_names.rs`, its slots as the names read them (`DrumSlots`);
  `src/capture.rs`, its capture, with the builder's library (`Capturer`); `src/pack.rs`, its
  one-shots (`OneShots`). The rules below hold for both.
- `src/preset.rs`: `mxm-preset` integration; Init generated from the defaults. The fifty factory
  kits are files in `presets/`, one JSON file a kit, installed with the plugin.
  `src/preset/kits.rs` (tests only): the kits' design, the generator that writes `presets/`, and
  their checks.
- `src/telemetry.rs`: peaks, the latched clip, the developer channel's requests, the tempo, and
  the shell's `Signals` (the slots the editor asks to hear, the capture `process` asks for, the
  last export's outcome).
- `src/editor.rs`: the reflowing editor after the drum machine's — the cards as layout trees, the
  model's knobs and their route rows, the kit-wide output row; `src/editor/kit_card.rs` the Kit
  card's cells (the shell's, struck and selected as this instrument's); `src/editor/binding.rs`
  re-exports the collection's one binding; `src/editor/tests.rs` its checks.
- `control-map.json`: Master and two kit LFOs, as the drum machine's; the per-slot controls mean
  different things per model and are not mapped.

# Local Contracts

## Identity and the parameter surface

- CLAP ID `dk.mxm.mxm-model-drums`; `bundler.toml`'s section agrees (a test holds it).
- **651 parameters, the brief's and Resample's, permanent**: a slot's `model`, twenty general
  controls `c01`…`c20` (named `Control k` for the host, the model's names on the panel), `level`,
  `pan`, `mute`, `solo`, `choke_group`, `output`, `midi_channel`, and four routes
  `route<r>_{source,target,amount}`; kit-wide `master`, three LFOs' `rate`, `shape`, `sync`, and
  `resample` (one additive ID, 2026-10-26; `the_ids_are_the_briefs_complete_unique_and_651`). Nested
  arrays add `_<slot>`. Never renumber, rename an ID or change a domain; later models add catalogue
  rows, not parameters.
- **The model domain is 0…255** over the fixed range, so a newly available model never remaps a stored
  one. Text accepts the labels, `Off` and decimal IDs; an unavailable ID reads `Unavailable <id>` and
  plays silence.
- **Init**: Big Rusty's kit, a model a slot on General MIDI's drum notes (`params::INIT_KIT`, the
  brief's Init assignments; the owner, 2026-10-16), each slot at its model's level in the factory
  kits that play it untouched (`params::INIT_DB`), every control at zero, routes Off, the hi-hats
  in choke group 1, nothing muted or reassigned (a test holds it). Activation builds its sixteen
  models side by side (`ModelLibrary::build`). `output_*`, `midi_channel_*` and `resample` are
  instance settings presets never carry.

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

## Slot names ([NOTES.md § Slot names](NOTES.md#slot-names-2026-10-26))

The drum machine's (the owner, 2026-10-26: "the ability to name the drums", "the drums should be
prenamed in the presets"), its rules kept:

- **Each slot is called something**: the name typed over it, or else the one made up from its
  model's kind (`bd1`, `sn1`, `ch1`; `params::made_up_names`, the drum machine's codes, the kinds
  held to the labels by `each_model_is_the_kind_its_label_names`). So every kit and Init read as
  named, with no text in a kit. An empty typed name follows the model again.
- **Typed names are the song's**: the persistent field `slot-names`, never in a kit, its capture or
  dirty comparison. **A kit load and Init empty them** (`Instrument::patch_replaced`); changing one
  slot's model keeps its name. `filter_state` makes the field canonical before any restore; a state
  without it empties the names, malformed data empties them, never refusing the state.
- **Every write of the names goes through the dirty-only GUI transaction** (`slot_names::announce`,
  each editor frame), never a full `set_state`.
- **The host is told** each Kit slot's name on its key and note port 0 (`slot_names::HostNames`,
  the nice-plug fork's note names): on channel -1 while no slot claims a channel, otherwise on each
  unclaimed one; a chromatic slot names nothing.

## Resample and the sample pack ([NOTES.md § Resample](NOTES.md#resample-2026-10-26))

The drum machine's (the owner, 2026-10-26: "It does not have the resample feature to make sample
packs"), its rules kept, the engine's half in the DSP's `capture`:

- `resample` is off in Init and every kit; no kit engages it. `Resample::activate` runs in `activate`,
  never in `process`; a failed capture leaves the instrument live.
- **One capture per engage**: nothing re-renders while engaged, as installing a kit cuts sound. To
  change a frozen kit: off, edit, on. Tune and Decay (Controls 1 and 2) stay live, read at the
  strike with their routes; Level, Pan and their routes, after the capture, as live.
- **Export writes the kit heard, under its name**: the patches its kit was captured from and the
  kit's name then (`mxm_drum_shell::capture::Heard`, the engage `Signals::frozen` names), Tune and Decay
  as set now, never an edit or a kit loaded since. **An activation keeps a kit at its rate whose patch has not moved** and
  captures one that has, as a state restored between two activations.
- **A capture renders with a clone of the builder's library** (`capture::Library`, built in
  `Default`), so a model a slot plays is not built again; a missing one is built in the clone.
- Running toggles go to the shell's `CaptureWorker` (`mxm_drum_shell::capture`), one thread per instance joined in its
  `Drop`. **Never use nice-plug's `AsyncExecutor::execute_background`; `task_executor` stays a
  no-op** (a GUI task only wakes the host).
- `Resample::service` (the shell's, from `process`) is a pointer swap with no allocation, lock or drop. The shell's `CaptureBank` hands kits
  over by ownership and keeps two retired slots. Only a kit carrying the current engage number
  (`Resample::engagement`) and rate installs; the worker abandons overtaken renders.
- A test standing in for the worker stops it first (`plugin.resample.worker = None`).
- `pack.rs` writes 24-bit WAV one-shots and a manifest through mxm-kit's `mxm-audio-file`, never
  `mxm-audio-file-decode`. Files stop before the mix: the capture's level, centred, Tune and Decay
  applied (`the_mix_cannot_change_an_exported_byte_and_tune_and_decay_do`). A pack's rate is fixed
  (`mxm_drum_shell::editor::PACK_SAMPLE_RATE`); the capture that plays follows the host.
- **Export requires Resample's kit installed**: disabled, with its reason, while Resample is off or
  still recording (`mxm_drum_shell::editor::export_blocked`), and refused by the capture thread too
  (`mxm_drum_shell::capture::EXPORT_NOT_READY`), as the parameters may not be what will play. It runs on the
  capture thread through the shell's `Gate`, and picks its folder through `mxm_ui::offthread`.
- **The capture thread stops for teardown at every step**: waiting for the builder's library
  (`capture::Capture`'s library, its lock tried in short steps), between the batches of models a
  capture's start builds, a batch the machine's cores' worth (`KitCaptureInProgress::begin_until`),
  between chunks of a render and of a one-shot, and every mebibyte of a pack's files
  (`pack::write_until`, the staging removed). What a teardown can wait for is one batch of builds,
  about one model's (`dropping_the_worker_mid_build_waits_for_that_build_alone`, run alone), or one
  mebibyte written. **A pack is written one slot at a time**, each one-shot's buffer reserved
  fallibly (`PackError::Allocation`), as a slot read slowly can be long. A kit named for a Windows device (`CON`, `AUX`,
  `COM1`, …) takes `-kit` (`pack::slug`).
- **A capture thread that could not start is said** (`Signals::capture_unavailable`): Resample
  stays live and correct, and Export is disabled with why.
- **A test writes its packs under the build's own folder** (`pack::tests::scratch`): never the real
  pack root, never on C:. An existing pack is never overwritten, and each write stages in a
  directory of its own (the shell's `pack`) whose rename takes the name, so two instances
  exporting at once write two whole packs.

## Reading the parameters

- **A slot's sound is read at its strike.** At an event offset the shell reads every slot's twenty
  controls (unsmoothed: a hit takes the value in force) and the keyboard's pitch — a claimed channel's
  key about note 60, the bend at ±2 semitones, the note's own tuning — and the engine strikes with
  them. A bend or tuning that arrives while a drum rings reaches its next hit (a v1 limit, the engine's).
- Level, Pan, the route amounts, Master and the LFO rates are smoothed every rendered sample (a
  rest renders none, *Realtime*); the model, the
  choke group, the routes' sources and targets, Mute, Solo and each slot's Output are read once an
  internal block (the host's values do not move inside a callback: no sample-accurate automation).
- Mute and Solo reach the engine as a Level of zero; Mute wins.

## Interface

- **The brief's cards, in paging order:** Kit, LFOs, Strike (Tune, Attack, Click, Pitch drop,
  Pitch decay, Velocity), Waveforms (Body, Skin, Ring and a decay each), Noise (Noise, Noise
  decay), Envelopes & tone (Decay, Tone), Output (Level, Pan, Output, All slots, Choke group, MIDI
  channel). The app bar: presets, the meter, Master, zoom, theme, and Resample with Export samples,
  the last a narrow bar folds into `…` (`mxm_drum_shell::editor::menu_items`), sized from the
  wider label (`mxm_drum_shell::editor::pair_width`).
- **The Kit card is the slots**, as the drum machine's (the owner, 2026-11-28: "that same layout
  for the other drum machines"; [NOTES.md § The Kit card](NOTES.md#the-kit-card-2026-11-28)): an
  even grid of sixteen cells, **4 × 4 at every width**, its floor and ceiling alike; it decides
  `MINIMUM`. Each cell is mxm-kit's `mxm_drum_shell::kit`: the slot's waveform with the name box,
  Mute, Solo and **the slot's model selector** inside it (`selector_sublabel_cut`, a name longer
  than the cell ending in "…", the whole name in its hover); the fill flashes with the slot's peak
  and the selected slot is outlined. There is no Model card. A model chosen or Solo selects its
  slot.
- **The name box** stands at the top left of its slot's cell, about eight letters wide
  (`mxm_drum_shell::editor::name_width`) and cut beyond; a slot with nothing to call it shows its number. It is a cursor
  stop (`SLOT_NAME_KEYS`): double-click or OPEN types, Enter keeps, Escape (BACK) cancels, and the
  hover says the whole name, the slot and its note or channel.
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
- **A click on a slot's waveform, or OPEN with the cursor on it, selects the slot and strikes
  it**, to hear it while editing (the owner, 2026-10-26; Enter rather than a key of its own, [NOTES.md
  § Hearing a slot](NOTES.md#hearing-a-slot-from-the-editor-2026-10-26)): at `AUDITION_VELOCITY`,
  through `Signals::request_audition`, which `process` strikes at its next buffer's first sample
  as a hit on that slot (a buffer of no frames leaves it for the next; `reset` drops it); the editor's GUI task wakes a host that let the plugin sleep (nice-plug's
  process wake). The waveforms are cursor stops (`SLOT_WAVE_KEYS`), as the name boxes are; the
  cursor opens on slot 1's name, so the keyboard check proves its edit on slot 1's Mute. Held by `a_click_or_open_on_a_slots_waveform_selects_and_strikes_it` and
  `a_slot_asked_to_be_heard_is_struck_at_the_next_buffer`.
- **A slot whose model this build does not play keeps the kick's cards, disabled**: a card's
  identity never depends on the slot. Its cell's selector names it (`Off`, `Unavailable <id>`),
  shown but never offered, and draws no waveform.
- **Routes sit on each knob's tucked bare `+` trigger**, over the four route slots. A knob's `+`
  trigger (`trigger_on_knob`) offers the sources not yet on it while a route slot is free; choosing
  one takes a free slot — one already aimed at that knob first, so a source added back keeps its
  depth — writing its source, target and (for a slot aimed elsewhere) a zero depth in one bracketed
  gesture, and reveals the knob's bordered active route group (title-only header + rows) at the
  bottom of the card. **An unrouted target takes zero vertical space** while its card reserves
  `stack_min_width`. **Each `+` is a cursor stop** (`modulate_key`, `mxm_ui::navigation::at`) while
  it offers a source. A row's remove switches its source off: one write, the depth kept. The rows
  follow the collection's route stack (`mxm_modulation_params::ui`), which draws one fixed pair per
  source and so cannot draw a slot.
- **Each cell's waveform** strikes a copy of its slot's model, built once per process (its tables
  and filter take a moment), at the slot's controls on a 1/64 grid, velocity 0.82
  (`PREVIEW_VELOCITY`), never on the audio thread and never on the editor's frame (the shell's
  `kit::Traces`, two at a time), cached per slot by the sound's signature.
- **Model notes are each model selector's hover text**, as the drum machine's (the owner's rule of
  2026-09-27: no help text on the panel), not the brief's §5 disclosure; and the brief's Noise card
  names a Character the kick does not have, so it is not drawn. Both recorded in the plan.
- The opening size (`editor::REFERENCE`) is measured by the hug check over every model but the
  three with a Noise card: it holds every card in one row, and theirs take two pages, as no window
  in the budget holds a seventh card in it. The minimum (`editor::MINIMUM`) holds the Kit
  card's 4 × 4, as the drum machine's, which the widest-card and bar checks hold.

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
  the one it has. **An export waits for them, before the callback's first hit** (`Export`, up to
  `EXPORT_WAIT`, then reported), as a render outruns the builder. Never on the host's background thread: a kit change builds for seconds, and a host
  that unloads the plugin after destroying it crashed in the build (`clap-validator`'s parameter
  fuzz, 0xc0000005, 2026-10-16); the plugin's drop stops and joins its thread.
- Event groups use fixed arrays and are built only at samples with events; buffers are processed in
  internal blocks of 64 samples.
- **A silent engine rests** (2026-11-04, [NOTES.md](NOTES.md#a-silent-kit-rests-2026-11-04)): at a
  sample with no event or audition, nothing sounding and `settled` finding every smoother
  `next_frame` advances at rest, `process` rests the engine (`Engine::rest`) to the next event or
  the internal block's edge and writes zeros (Master is above zero, so they are what rendering
  writes). A settled smoother's `next` returns its target and stores nothing, so skipping it is
  exact. A smoother `next_frame` comes to read joins `settled` in the same change
  (`a_parameter_gliding_where_a_sample_reads_keeps_the_kit_from_resting`,
  `a_silent_kit_rests_what_rendering_every_sample_makes`). A GUI edit landing in a rest is seen at
  the next event or block edge.
- `ProcessStatus::Tail` is returned while any slot rings, otherwise `Normal`; its length is the
  longer of seven seconds and what the frozen hits have left to read (`Engine::frozen_tail_frames`:
  a capture runs to eight seconds, and Tune down reads it slower).
- **Captures are rendered on the plugin's own capture thread** (`mxm_drum_shell::capture`), asked for by one
  relaxed store in `process` (`Signals::request_capture`) and handed back through `CaptureBank`'s
  pointer swaps; the plugin's drop stops and joins it.
- **Subnormals are flushed to zero around every process call** (nice-plug's
  `unsafe_flush_denormals`, the host's setting restored after; 2026-10-25): a voice's fading
  envelopes and filters reached them, each costing the processor many times a normal number; the
  synthesized kick ran 221 → 151 ns a sample. Offline renders (the DSP's examples and tools, the
  kits' checks) run without it.

# Work Guidance

- Keep maker, library and model names out of labels, presets and parameter values; the research
  mapping is not in this repository.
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

Review pictures of every page at the opening size and the minimum width, light and dark:
`MXM_PICTURES=after cargo test -p mxm-model-drums --lib tree_pictures -- --ignored`, written below
the build's target folder, in `layout-tree/mxm-model-drums/after/<width>x<height>/`.

The editor carries the collection's standard checks (`mxm_plugin_test::paging_checks`,
`mxm_plugin_test::keyboard_checks`, `mxm_plugin_test::tree_checks`): the opening size hugged, the bar in the minimum
window, every page fitting at five sizes and both scales, the widest card at the minimum, no overlap,
no text clipped with every route present, the keyboard cursor reaching and operating every drawn
parameter in every slot (a route's target and the controls a slot's model hides are drawn by no
control), and the tree checks on every card shown in every state (Init, the ringing kick's every
card, every route present, four routes on one knob, LFOs synced, slot 16, an unavailable model). Its own: the route slots' add and remove, what a knob offers, the kit-wide
output row, the readings, the trace following the controls, each cell's selector keeping its id
whichever slot is selected.

The shell's tests hold the 651 IDs complete and unique, Init, model and target text, presets pairing every
host parameter with its own ID, the event rules (same-offset velocities in any order, the claimed
channel's pitch about note 60 with bend and tuning, choke after release, panic, both saturation
policies), both audio layouts and stereo fold-down, Mute and Solo, and the plugin's own `process()`:
each slot on exactly its port, a Kit hit equal to the reference kick through the pan law's centre, and
Master, Mute and Solo on the slot ports. The slot names' (Init's made-up names, typed names, a kit
load and Init emptying them, the canonical field restored through the wrapper, the host's note
names) and Resample's (engaged at activation playing the capture, a kit of an earlier engage never
installing, an edit while frozen rendering nothing, a same-rate reactivation capturing a changed
patch, the capture itself, its one-shots and an Export through the shell's thread); the bank, the
thread, the state machine and the pack's writer are tested in `mxm-drum-shell`.

# Child DOX Index

No child AGENTS.md files. This document covers the plugin.
