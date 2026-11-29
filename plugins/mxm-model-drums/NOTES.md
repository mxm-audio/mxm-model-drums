# NOTES — plugins/mxm-model-drums

The reasoning behind [`AGENTS.md`](AGENTS.md)'s rules that is still in force: sources,
measurements and the owner's dated rulings. The rules themselves are there.

## The factory kits' balance (2026-10-25)

**Why loudness, not peaks.** The first fifty kits were balanced on each model's loudest 50 ms. The
owner heard them (2026-10-25): "the cymbals are too loud", and "I would expect bass drum and snare
to be dominant". Read on ITU-R BS.1770's momentary loudness (K-weighted, 400 ms), every model alone
with every control at zero, struck at velocity 0.8 (`print_the_models`), the recorded kit's
cymbals were up to 11 LU louder than its kick and snare: the kick −24.1 LUFS and the snares −25.8
and −27.0, against the 17-inch sizzle crash −15.3, the china −15.7, the stack −14.8 and the ride's
edge −17.9; the toms −19 to −22. A 50 ms window sees a cymbal's strike and none of its ring, which
is most of what a listener hears of it.

**The order, from mixing guides.** The owner asked (2026-10-25): "how are drums usually mixed,
there must be info about that online." No source gives one standard table; they agree on the
order, which `role_lu` follows:

- The kick and the snare are the loudest of the kit, within a few decibels of each other: the
  kick leads in electronic, hip-hop and pop music, the snare in rock. One engineer's starting
  faders: kick 0 dB, snare −2.5, toms, hi-hat and overheads −10 (Avid, *Mixing drums*,
  avid.com/resource-center/mixing-drums; Valgaray, *Drums: the skeleton of a track*, part II).
- The hi-hats come next; crashes, rides, shakers and toms "can be as loud or soft as you like"
  but are "not louder than the kick, snare, and hi-hats" (Integraudio, *How loud should drums
  be*, integraudio.com/how-loud-should-drums-be). Measured sessions there: kick −13 and snare
  −17 LUFS in one; kick and snare −19 and hi-hats −25 in another.
- Overheads at about 60 % of the kick and snare (about −4.4 dB), and peaks of kick −10, snare
  −12 and overheads −18 dBFS as starting points (MixingGPT, *How to mix drums*, 2026).
- Judge loudness by LUFS or RMS, not peaks (Integraudio).

So: kick and snare 0, a second snare −2, toms −3, rims and side sticks −6, closed and open hats
−8 and the pedal's hat −12, LU under the kit's kick and snare. The cymbals went in at crash −8,
china −9 and ride −10, and the owner heard them (2026-10-25): "The cymbals are still way too
loud"; 6 dB further down, then (of crash −14) "another 4 dB for them": crash −18, china and stack
−19, ride −20; then "cymbals are generally still 6 db too loud in the presets": crash −24, china
and stack −25, ride −26. "When i say cymbals I also meant the hihats sounds", every cut the hats'
too (the owner's choice of 16 dB, all three): the closed and open hats −24, the pedal's −28. A momentary
loudness meter weighs a cymbal's ring as it does a drum's body; the ear does not. A kit's `Mix` leans from it: a rock kit's snare forward, a jazz kit's kick back and its
ride and pedal hat up, a hip-hop kit's cymbals back.

**The anchor.** `ANCHOR_LUFS` (−26 LUFS at velocity 0.8) is about as loud as the recorded kick
and snare play with their hardest hits at −1 dBFS: the levels are cuts for nearly every key, and a
kick or snare that cannot reach its place lowers its whole kit, so they stay in front.

**The automix** (the owner: "probably a good idea to save that. An automix function is useful").
`level_the_kits` measures, places and writes the levels into the design. It stays the only way a
kit's level is set; a feature for players to use is after the first release (ops' `notes/todo.md`).

**Init's levels** (`params::INIT_DB`) are the kits' own, not the automix's (the owner,
2026-10-25: "did you also fix the cymbal levels on the init patch?", then "dont use automix, you
already have the values"). Each is the level a factory kit gives its model untouched, in an even
mix: Open Studio's for eleven of the sixteen, whose kick and snare are Init's. The China 18 is
Metal Shop's and the 17-inch sizzle crash and 19-inch sizzle ride Sixties Pop's, kits placed as
Open Studio is (their shared untouched keys sit at the same levels). The stack is Trash Can's
−38.4 dB raised by the 2.1 dB that kit sits under them (its foot splash −37.6 against −35.5).
The 14-inch tom is played tuned only: Open Studio's at +2 and +5 semitones, −6.9 and −6.7 dB, put
it at −7.0 untuned.

## Variety (2026-10-25)

The owner: "there is not much difference in the drum sounds. They should be much more varied."
The first fifty moved their drums by a few decibels and a tenth of a decay; the design now moves
them by fifths and octaves, decays from a fifth to five times, tone from a quarter to three times,
and uses the synthesized kick and snare for what the recorded ones cannot be. Distance is the
bank's print (`key_distance`: three bands and the RMS frequency in four windows, each against the
key's own energy, so level and pan read zero). `KEY_APART_DB` is 1 dB, a decibel of print on
average over the sixteen cells. At the first redesign ten kick pairs and three snare pairs fell
under it, each a pair a listener would call the same drum (two kicks both on Low mids +7 with the
lows down, for one); they were made apart.

## The Kit card (2026-11-28)

The owner, of the drum machine's 4 × 4 Kit card: "The 4x4 looks great now. We need that same
layout for the other drum machines." So the two slot cards and the Model card became one Kit card,
the drum machine's: sixteen cells, each its slot's waveform with the name box, Mute, Solo and the
model selector drawn inside it, the cell mxm-kit's (`mxm_drum_shell::kit`) for both. What stays
here is how a slot is struck for its trace (a copy of its model at the slot's controls, as the
sound display struck the selected slot's), the signature, and the selector's list, ungrouped.

- **The cell is the drum machine's size**, so the minimum window rose with it, from 444 to 670.
- **The "Big Red" names are long, and their last word tells them apart**: in a cell's caption 28 of
  the 58 are cut with "…" (Init's one, *Big Red Crash 17 sizzle*), against the drum machine's 9 of
  94. The whole name is in the hover, the accessible name and the open list. Measured 2026-11-28;
  left to the owner.
- **The opening size fell from 1841 to 1486 wide**, 783 tall as before: at the quarter-4K budget
  the 4 × 4, the LFOs, Strike and Waveforms fill a row, and Envelopes & tone with Output take a
  page of their own, where the slot cards had let every card share one.

## Hearing a slot from the editor (2026-10-26)

The owner: "When I click the model name with the mouse, the drum should play", "It is just meant as
an easy way to test the sound when editing", and for both drum plugins. Asked for its key, a job of
its own was offered on Z, the one key free in the language's block; the owner: "No. I dont want to
use a whole key for such a small job. use enter", since "enter also has a subtext of 'end of line'
like in now we cant navigate or edit so end/finish this", "and it is easy to hit with your fingers
on the keys". So it is OPEN, on the slot's waveform alone: on a knob OPEN still types the value. A test
hit is 100 of 127, a DAW's usual note, so it plays the strength a hit is mostly played at rather
than the hardest.

## Slot names (2026-10-26)

The owner: "Model drums is lacking features from the drum machine. Like the ability to name the
drums. ALso the drums should be prenamed in the presets." Ported from the drum machine
(`mxm-drum-machine`'s `plugins/mxm-drum-machine/NOTES.md`, *Slot names*, where the reasons are),
its rules unchanged: a made-up name from the model's kind and how many slots before it play that
kind (`bd1`, `sn2`, `tm3`), a typed one over it, the song's and never a kit's, emptied by a kit
load or Init. **"Prenamed in the presets" is the made-up names**: the drum machine's kits carry no
text either, and a kit naming its slots would need the shared preset format to change.

- **The kinds and codes are the drum machine's**, so a host's drum lanes read alike across the two
  instruments: a kick `bd`; a snare `sn`, its rimshot, edge, brush and mallet too; a sidestick or
  any rim click `rs`; a tom `tm`; a hi-hat closed, closed with brushes or the foot's chick `ch`,
  every other hi-hat `oh`; a crash `cr`; a ride `rd`; a china or the stack `cy`. Held per model
  beside its label in `params::AVAILABLE_MODELS`; `each_model_is_the_kind_its_label_names` is the
  rule, so a new model's kind cannot contradict its label. Init reads bd1 rd1 sn1 cy1 sn2 tm1 ch1
  tm2 cy2 tm3 oh1 cr1 tm4 cr2 rd2 rd3.
- **Model drums now names its keys to the host**, which the plugin conventions ask of a drum
  instrument (*A drum instrument names its keys*) and it had not done.
- **The editor**: the slot number's box became the name box, so the slot cards grew and the
  opening size with them (`REFERENCE`, measured by `the_opening_size_is_the_budget_hugged`). The
  name box's OPEN goes through the cursor's `navigation::take_type`, as the model name's does.

## Resample (2026-10-26)

The owner: "It does not have the resample feature to make sample packs." The drum machine's
design (its `NOTES.md`, *Resample is an instance setting*, and its plan §4.7), ported, the DSP's
half in `mxm-model-drums-dsp`'s `capture` and the plugin's in `mxm_drum_shell::bank`, the shell's capture thread (`mxm_drum_shell::capture`),
`pack` and the app bar's pair. What differs, and why:

- **The models are not built again.** A capture renders with a clone of the builder's library,
  whose tables are shared, so a model a slot plays costs nothing to capture. Measured on Init
  (release, subnormals flushed): its sixteen models take 3.85 s to build, which the builder has
  done before Resample is turned on; the capture from the built library 0.95 s, 17.5 MB, the
  cymbals truncated at the eight-second cap.
- **Frozen costs a ninth of live**: Init's sixteen slots struck together every half second for
  ten seconds, 18.1 % of a core live and 2.0 % frozen.
- **A frozen hit's Tune and Decay are read at its strike, with their routes**, as a live strike
  reads its controls, so a route on Tune still varies each hit; the capture is taken at Tune's
  reference and the Decay set, as the drum machine's.
- **Its level follows the captured model's own velocity law** (`capture::velocity_gain`): a sound
  recorded at one strength by the live law exactly, any other's by its velocity against the
  capture's 0.82. Its tone stays the capture's: the named loss, as the drum machine's.
- **A restarting model's new hit fades the old over the de-click**, as live, where the drum
  machine's reader ends it at once; a ringing kit drum's hits overlap. A choke group's cut fades a
  frozen slot over the same de-click: a hi-hat's pedal close and the china's grab are the live
  models' and are not replayed (the choke articulations are captured as their own models).
- **The code review's four findings** (`/agent-loop`, round 1, 2026-10-26), each with its test:
  Export rendered the parameters, so an edit while frozen reached the pack though it is not heard:
  it now renders the patches the playing kit was captured from, under that kit's name (a kit
  loaded while frozen is not what plays either: the drum machine's review of the same fix), kept
  per engage beside the gate
  (`an_export_while_frozen_writes_the_kit_heard_not_an_edit_since`). A reactivation at the same
  rate kept the old kit even when a state restored between the two had changed the patch: it now
  compares the patches (`a_same_rate_reactivation_captures_a_changed_patch`). A frozen ringing drum
  had four readers where live rings twelve, the fifth hit cutting the first: it now has
  `RING_VOICES` and a spare, the hit taking the last fading the oldest
  (`a_frozen_ring_keeps_the_live_ring_count_and_fades_the_oldest`). Two instances exporting the
  same kit at once could share one staging folder: each now claims its own, and the rename takes
  the name (`two_exports_at_once_write_two_whole_packs`). The drum machine's Resample had the
  first two and the last as well, fixed there the same day.
- **The whole change, reviewed again once pushed** (`/agent-loop`, 2026-10-26): Export was
  enabled once Resample was on, and in the moment before its kit installed it wrote the
  parameters, which an edit then could make other than what plays; it now waits for the kit, in
  the editor and on the capture thread. The capture thread's work stops for the plugin's teardown
  between the files of a pack, and between the models a capture's start builds
  (the worker clones the builder's library, so a model the builder had not yet built is built
  there), so closing a project during an export to slow storage does
  not hold the host. A kit called `CON`, `AUX` or another Windows device name could not be
  exported: it takes `-kit`. A failure to
  start the capture thread, first declined, is said since round 2.
- **Round 2 of that review**: a frozen hit can outlast the seven-second tail a host is told (a
  capture runs to eight seconds, and played slower it lasts longer), so the tail told is the longer
  of the two, read from the frozen hits. A one-shot's render stops for teardown between chunks, and the wait for the builder's library,
  which holds its lock while it builds a model, is tried in short steps;
  a teardown waits at most for one file's write or one model's build. A capture thread that could not start is
  now said, Export disabled with why, where it waited silently: the case needs the system out of
  threads, but saying so costs one flag.
- **Round 3**: an export held every one-shot before writing any, and sixteen eight-second cymbals
  read four octaves slower come to about 400 MB, an infallible allocation that fails aborting the
  host: a pack is now written a slot at a time, each buffer reserved fallibly. A file is written
  a mebibyte at a time with the cancel checked between, so a slow card never holds a teardown for
  a whole file. The tail is worked out in integers, as a float rounds a long one down. A
  capture's start builds its missing models in batches of the machine's cores, as the library
  builds them side by side (round 1 had made them one at a time, losing that), checking between;
  the teardown's wait during a build is measured against that build alone
  (`dropping_the_worker_mid_build_waits_for_that_build_alone`, ignored: with every other test
  running it times their load). `clap-validator`'s `process-varying-sample-rates` times out at
  45 s, and so does the build before this day's work (`3af4ae4`, validated the same day): it plays
  Init at every rate from 1 kHz to 768 kHz, and the builder builds Init's sixteen models again at
  each, so it is not this change's; left for its own fix.
- **The plugin side, shared with the drum machine** (the owner, 2026-10-26: "model drums and drum
  machine be refactored to share more code?", then "yes, commit it and start"; the workspace's
  `ops/plans/plan-drum-shell.md`): what the two copies had the same moved to mxm-kit's
  `mxm-drum-shell`. What only model drums knows stays here: its capture with the builder's library
  (the closure that waits for the builder's lock in short steps), its one-shots through its reader
  (the rate fixed at the strike, thirteen readers), its Resample help. No behaviour moved: every
  remaining test kept its assertions; the generic ones are the shell's now.
- **The worker's tests use a library with their model already built**, as the builder's is:
  teardown is bounded by a render's chunk, and a model's build inside a capture's start is not
  (`dropping_the_worker_stops_it_promptly_even_mid_capture`).

## A silent kit rests (2026-11-04)

- **Silence cost about 1 % of a core** (the owner: "Every cycle counts"). Through `process` at
  48 kHz, both layouts, a silent kit cost 1.03–1.16 % of a core: half the engine stepping every
  sample, half the hundred smoothers `next_frame` advances and the frame's writes around it. Resting
  (`AGENTS.md` § Realtime) takes it to 0.08–0.13 %: Init never struck, sixteen `Off`, and Init 30 s
  after every slot rang. Where the rest goes: the DSP's NOTES.md § *Speed work*.
- **Its test's reference never rests**: one-frame buffers alone would rest a sample at a time, so
  each also carries CC 3, which nothing reads, making every sample an event's. Against it, buffers
  of 512 that rest render the same bits, through routed hits, chokes and a glide of every smoothed
  parameter (`a_silent_kit_rests_what_rendering_every_sample_makes`).
- **Validated on install**: clap-validator 0.4.1 ran 44 tests, 33 passed. `process-varying-sample-rates`
  times out at 45 s, as since 2026-10-26 (§ *Resample*), and so does `param-fuzz-basic`, twice on
  this build and twice on `81e43b3`, the build before the rest: not this change's, left for its
  own fix. The three preset-discovery tests failed, `clap_preset_discovery_provider::init()`
  returning false: the validator refuses every Windows preset folder (mxm-kit's `known-issues.md`).
  With its patched build (2026-11-05) they pass, the fifty kits indexed and loaded, and the run is
  36 passed, the two timeouts its only failures.
