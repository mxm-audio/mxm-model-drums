# mxm-model-drums — UI and catalogue brief

Required by mxm-kit's `docs/MXM_DESIGN_SYSTEM.md` §14 and written before the plugin exists. Product architecture:
`plans/plan-mxm-model-drums.md` (its D0) and `plans/plan-mxm-model-drums-plugin-v1.md` (the first
version). The first model's sound: `plans/plan-mxm-model-drums-synth-kick.md`.

**Plugin:** `mxm-model-drums`; permanent CLAP id `dk.mxm.mxm-model-drums`. Stereo instrument output
and sixteen mono slot outputs, no audio input. Sixteen retriggerable slots on MIDI notes 36–51, each
choosing one model from the append-only catalogue in Appendix A. **The instrument makes realistic
acoustic drums and goes far past them** (the owner, 2026-09-29/30: "The goal is realistic drums";
"It is a creative tool, so range should extend way past real drums. Like resonance does on filters
and have created whole musical genres").

**Evidence standing:** the first model, the Ringing kick, is synthesis — three wavetables of set
overtones under three shared envelopes, an animated filter over noise, a click — tuned by listening
against a research-only recording of an open kick (the listener and the owner's ear the ruler; no
recording, render or per-partial curve ships). It is the owner's reference (2026-09-30): its sound is
**listening-approved** ("It is almost perfect"), its evidence **tuned against one kick**.

---

## 1. Primary sound-design task

**Build a playable kit of drums that sound real, then push them anywhere.** The primary gesture is:
select a slot, choose a model, and shape it around its zero — the real drum — into sounds no drum
makes. The editor leads with the sixteen-slot inventory, then the selected slot's model and its
controls. It does not lead with a step row: sequencing belongs to the host.

## 2. Controls reached for most

1. **Model** — the defining choice, the collection's caret selector.
2. **Tune** — Control 1: the whole drum, every overtone and ring together, as a
   head's tension moves it.
3. **Decay** — every part of the drum's ring together.
4. **Body, Skin, Ring** — the kick's three waveforms: the body (its fundamental and partner), the
   second skin with the strike's short lines, the long ring; a level and a decay each.
5. **Attack** — the strike's hardness: how fast the waveforms rise and how loud the contact is.
6. **Click** — the beater's tick.
7. **Pitch drop / Pitch decay** — the depth and time of the fall in pitch at the strike.
8. **Noise / Noise decay** — the ringing noise over the drum, its level and length.
9. **Tone** — brightness: the waveforms' filters and the noise's tilt.
10. **Velocity** — how far a soft stroke moves from a hard one.

Model, Tune, Decay and Tone are Primary controls on the selected slot's cards; the rest are Standard
or Compact according to measured card fit. Each slot's cell also carries Mute and Solo. **The panel shows
a model's own controls under its own names, and only those** — the host sees each slot's controls by
general names (the owner, 2026-09-30: "We can show generic names to the host, and then show other
names in the interface"; "There is not really any reason for clap to show things that cannot sound").

There is no source panel to cover: the model is original. Its controls are its synthesis sections
(`crates/mxm-model-drums-dsp/src/synth_kick.rs`, `Controls`), approved by the owner on 2026-09-30
("your parameters looks good").

## 3. Signal flow that must be visible

```text
MIDI 36–51 ─► slot 1…16 ─► model voice ─► level / pan / mute / solo ─┬─► stereo sum ─► Master
                            │                                        └─► slot output 1…16
       the Ringing kick:    ├─ body, skin, ring (three wavetables, each its envelope and filter)
                            ├─ ringing noise (the animated filter) and the contact
                            └─ click

LFO 1 / LFO 2 / LFO 3 (kit-wide) / Wheel / Pressure / Velocity / Random
        └─► each slot's own routes ─► that slot's controls
```

Relationships to understand without a manual:

- **Sixteen slots, a growing catalogue.** Slot count is how many drums play at once, not how many
  models exist.
- **One slot is one retriggerable drum.** A new hit restarts the slot's drum; the ring it cuts fades
  in a bounded de-click (the owner, 2026-09-30), never a click.
- **The real drum is zero.** Every control at zero plays the model's reference; every range reaches
  far past it.
- **A hit is its own velocity.** No accent. Velocity moves the sound as a softer stroke does —
  lower, darker, less beater, more ring (the model's reference) — and the Velocity control scales that.
- **Choke is an assignment.** Slots sharing a Choke Group cut each other through the de-click;
  nothing chokes unless assigned. A hi-hat that rings open (open, half open, its foot splash, brushed open) cut is closed instead: its ring falls as the
  closed hat damps its own (`Model::close`, 2026-10-17).

## 4. Play view

As `mxm-drum-machine`'s: no authored Play tab; paging opens on the first **Slots** card, where the
kit is read and a slot selected; the app bar carries presets, Master, the output meter, and the
drum machine's Resample and Export samples (the owner, 2026-10-26: "the resample feature to make
sample packs"). The slots are the **Kit card**, the drum machine's (the owner, 2026-11-28: "that
same layout for the other drum machines"): sixteen cells, 4 × 4 at every width, each its slot's
sound drawn as a waveform from its real DSP, with the slot's name box (the drum machine's: a made-up
name such as `bd1`, typed over at will; the owner, 2026-10-26), compact `M`/`S` and its model
selector drawn inside it; a click or OPEN on the waveform selects the slot and strikes it to be
heard (the owner, 2026-10-26), and the cell's fill flashes with its activity. Selection is
unmistakable across the cell and never moves a control.

## 5. Advanced controls and disclosure

No control is hidden because a model does not use it; an unavailable axis is reduced in emphasis with
its reason in its tooltip. **Model notes** are each model selector's hover text: what the sound
is and does, in the player's words. There is no setup drawer, randomiser or model editor. The kick's
overtone tables — the ratios and levels inside each waveform — are the model's identity, not
controls, in this version.

Routing is parameter-local and slot-local, with **four route slots per drum**: a route is a source, a
target among the slot's controls, and an amount, shown as a row under the knob it moves; a knob's
add action takes the slot's first free route. The selected slot decides which routes the rows edit.

## 6. Categories, cards and grouping

| Category | Stable cards |
|---|---|
| Performance | `kit`: the sixteen slots' cells, each with its slot's model selector. |
| Modulators | `lfos`: three kit-wide LFO rows — Rate, one Sync button (the collection's quarter note), Shape. |
| Generators | `strike`: Tune, Attack, Click, Pitch drop, Pitch decay, Velocity. `waveforms`: Body, Skin, Ring and a decay each. `noise`: Noise, Noise decay, Character. |
| Tone | `envelopes-tone`: Decay and Tone. `output`, last: Level and Pan, then Output, the **All slots** row, Choke Group and MIDI channel — as `mxm-drum-machine`'s. |

Each card's route rows sit under the controls they move. Selecting a slot changes the bound parameters,
never a card's identity or order; a model decides which of its controls each card shows and under what
names.

## 7. Identity accent

The collection's default teal (dark `#4CC9D8` / light `#247F91`); no raw colour, no new token.

## 8. Live visualizations

1. **Slot activity**: each Kit cell's fill, as the drum machine's.
2. **Each slot's sound**: its Kit cell's waveform, rendered from the slot's real DSP and its current
   controls off the audio thread and off the editor's frame, cached by a parameter signature — the
   attack in detail, the tail compressed — so a turned control visibly changes it.
3. **Output**: per-slot peaks; the app bar's master meter with a latched clip. No limiter or
   automatic gain.

Telemetry is atomics or bounded lock-free state written once per block; nothing locks or allocates
on the audio thread.

## 9. What is removed, and why

| Removed or kept out | Why |
|---|---|
| Recordings, samples, sample import | The instrument synthesises; no recording or value read from one ships (plan-mxm-model-drums §1). |
| Per-overtone editing in this version | The tables are the model's identity; the waveforms' levels and decays are the controls. A table editor is a later model question. |
| The analysis tools that tuned the kick | Research tools (`examples/`), not product. |
| Compressor, EQ, distortion, reverb, the room | Not the drum's; the room is the kit-level `mxm-drum-room` product, later. |
| Internal sequencer, patterns, tempo | The host and the player own sequencing. |
| Maker, library and model names in labels and presets | Collection naming contract; the research mapping lives in the plans. |

## 10. Quarter-4K fit, minimum size and 200% zoom

As `mxm-drum-machine`'s: the opening size is derived and hugs the cards with Model notes open under
1920 × 1080; the minimum holds the widest card and gutters, measured by the house's tests; at 200 %
zoom paging and reflow keep every control. Verification renders every page and slot binding in both
themes at 1× and 2× and operates the real controls.

---

# Permanent product surfaces fixed at D0 and extended additively

## Model selector representation

- Plain-value domain: integer **0…255**, fixed permanently. `0` is **Off**: silent, restorable, not
  offered for new assignments (Mute owns silence).
- IDs are reserved in Appendix A. A reservation becomes available only when its model renders in the
  plugin; reservations never move or change meaning; new models take the next unused ID.
- Presets and state store the normalised value over the fixed domain, so a newly available model
  never remaps a stored one.
- The editor offers only available models, in ID order, mapping the list index to the stable ID.
  A reserved-but-unavailable or unassigned ID selected by automation or text plays Off while the
  editor shows `Unavailable <id>`. Text accepts the exact labels, `Off` and decimal IDs.

## Per-slot parameters

nice-plug's nested arrays make the full IDs `<suffix>_1` … `<suffix>_16`; the one-based number is part
of the permanent ID. **A slot's sound controls are general: the host sees `Slot N Control k`, the
panel the model's own names** (the owner, 2026-09-30). Every model's controls are deviations whose zero
is its reference; a control a model does not use is an exact no-op and is not on its panel.

| Suffix | Host name inside slot N | Kind |
|---|---|---|
| `model` | `Slot N model` | Fixed-domain stepped integer; Init chooses the kit (§ Init assignments). |
| `c01` … `c20` | `Slot N Control 1` … `Slot N Control 20` | The model's controls, bipolar, zero its reference; what each moves, its name on the panel and its reading are the model's (Appendix A). |
| `level` | `Slot N level` | Linear gain formatted dB; Init balances the kit. |
| `pan` | `Slot N pan` | Bipolar stereo placement; centre is reference. |
| `mute` | `Slot N mute` | Boolean post-voice silence; Mute wins over Solo. |
| `solo` | `Slot N solo` | Boolean post-voice isolation. |
| `choke_group` | `Slot N choke group` | Stepped `Off`, `1`…`16`; a kit setting presets carry. |
| `output` | `Slot N output` | `L+R` or `1`…`16`; an instance setting presets never carry. |
| `midi_channel` | `Slot N MIDI channel` | `Kit` or channel `1`…`16`; an instance setting presets never carry. |

**The first seven controls mean the same in every model**, so automation keeps its sense when a slot
changes model: 1 Tune (semitones), 2 Decay (every part of the ring together), 3 Tone (brightness),
4 Attack (the strike's hardness), 5 Velocity (how far a soft stroke moves from a hard one; the bottom
velocity-as-level only), 6 Pitch drop (the fall in pitch at the strike), 7 Pitch decay (its time). A
model without an honest meaning for one leaves it an exact no-op. From 8 on the order is the model's
own (Appendix A).

**Ranges reach far past the drum** (the owner, 2026-09-30): times to an eighth and eight times the
reference, levels from off to well above it, pitch two octaves either way, the pitch drop from none to
far past any skin, brightness an octave and more either way. The exact curves and smoothing are
measured before the first bundle and then become compatibility surface; the IDs above are frozen now.

## Global and routing IDs

Global: `master`; `lfo1_rate`, `lfo1_shape`, `lfo1_sync` and the matching `lfo2_*`, `lfo3_*` — their
ranges and defaults as `mxm-drum-machine`'s (0.05–20 Hz; 0.70, 1.30 and 4.00 Hz; Sine, Triangle,
Sine; Sync off).

**Four route slots per drum** (the owner's principle: the host holds what the panel can show at once),
each three permanent IDs:

```text
route<r>_source_<slot>    Off, LFO 1, LFO 2, LFO 3, Wheel, Pressure, Velocity, Random
route<r>_target_<slot>    Off, Control 1 … Control 20, Level, Pan
route<r>_amount_<slot>    bipolar; one full route reaches one complete bipolar target unit
```

with `r` 1…4. Three LFO values are made once per sample for the whole kit; route amounts smooth for
15 ms; a route with Off as its source or target contributes nothing and keeps its amount. Velocity
reaches each hit directly (through Control 5) and is also a route source.

**A recorded deviation.** The collection's modulation standard (mxm-kit's `crates/mxm-modulation-params`,
`plans/plan-modulation-routing.md`) gives every target a presence and an amount for every source;
`mxm-drum-machine`'s sixteen slots made that 2,912 ids. Here each drum has four route slots instead —
650 parameters in all (651 with Resample's, 2026-10-26), where the full grid would have been about
4,700 — by the owner's ruling. The
rows stay derived from parameters, so a preset alone decides the panel, as the standard requires.

## Init assignments

Every control and route amount zero, every route's source and target Off; LFOs at their defaults,
Sync off; Level at the kit's balance, Pan centred, Master open. **Init plays Big Rusty's kit** (the
owner, 2026-10-16: "please add the drums to the init", "so I dont have to do it manually"), each
model where General MIDI's drum map puts its kind, and the cymbals that map has no note for on the
notes of drums the kit lacks; the hi-hats choke each other (group 1). `params::INIT_KIT` holds it.

| Note | Slot | Model | Note | Slot | Model |
|---|---|---|---|---|---|
| 36 | 1 | Big Red Kick 24 open | 44 | 9 | Big Red Stack |
| 37 | 2 | Big Red Ride 22 bell | 45 | 10 | Big Red Tom 15 |
| 38 | 3 | Big Red Snare 14 A | 46 | 11 | Big Red Hi-hat open (choke 1) |
| 39 | 4 | Big Red China 18 | 47 | 12 | Big Red Crash 17 sizzle |
| 40 | 5 | Big Red Snare 14 B | 48 | 13 | Big Red Tom 14 |
| 41 | 6 | Big Red Tom 22 | 49 | 14 | Big Red Crash 17 |
| 42 | 7 | Big Red Hi-hat closed (choke 1) | 50 | 15 | Big Red Ride 19 sizzle |
| 43 | 8 | Big Red Tom 18 | 51 | 16 | Big Red Ride 22 |

Its sixteen models are built together at activation, on as many threads as the machine has.

**Fifty factory kits follow Init** (the owner, 2026-10-25: "we need 50 presets base on the models
that are in the plugin at this time"), on General MIDI's drum map, the hi-hats choking each other
as Init's do; their design and the checks that hold them are the plugin's `src/preset/kits.rs`.

---

# Appendix A — reserved model catalogue

Pitch laws: **W** the wavetables' playback rate (every overtone together), **M** modal (a membrane's
modes), **—** unavailable. Evidence and listening are separate fields and are never merged.

| ID | Label | Family | Live / rendered | Controls used | Pitch law | Shared objects | Evidence | Listening | Status |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Ringing kick | Kick | Live | 1–16 | W | None (one per slot) | Tuned by listening against one open kick's recordings (Virtuosity's hard layer 36 established differences, its takes against each other 3–12; soft and middle through the velocity morph, 69 and 54, at the recording's pitch) | Owner: "almost perfect" (2026-09-30); its soft hits at the recording's pitch chosen by ear (2026-10-09) | **Available at D1** |
| 2 | Membrane kick | Kick | Live | to be mapped | M | Its heads and shell | The physical kick of `drum.rs` (`reference::kick_22`) | Owner: "sounds good" (2026-09-29) | Reserved; available when its controls are mapped |
| 3 | Membrane snare | Snare | Live | to be mapped | M | Its heads, shell and wires | The finished Frankensnare-derived snare (plan-mxm-model-drums revision 21) | Owner: "good enough" (2026-09-27) | Reserved; available when its controls are mapped |
| 4 | Snare | Snare | Live | 1–20 | W | None (one per slot) | Built from one wired snare's recordings by the TWF build, no hand step (Virtuosity's layers 5, 19, 33: 49, 75, 50 established differences; its neighbouring layers against each other 37–46, 65–68, 21–34) | Owner: "good enough" (2026-10-09) | **Available** |
| 5 | Damped kick | Kick | Live | 1–17 | W | None (one per slot) | Built from one pillowed kick's recordings by the TWF build (Big Rusty's damped kick, layers 2, 8, 13: 46, 49, 26 established differences), its soft and middle strikes then set by ear (39, 46, 26) | Owner: "very good" (the hard hit), "good enough" (2026-10-09) | **Available** |
| 6 | Big Red Kick 24 open | Kick | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from an undamped 24-inch kick (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand (`docs/hand-tuning-a-drum.md`) | Owner: every hit approved (2026-10-16) | **Available** |
| 7 | Big Red Snare 14 A | Snare | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from a 14-inch snare, its low first swing (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand (`docs/hand-tuning-a-drum.md`) | Owner: every hit approved (2026-10-16) | **Available** |
| 8 | Big Red Snare 14 B | Snare | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the same snare, the attack's peak at 3 ms (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand (`docs/hand-tuning-a-drum.md`) | Owner: every hit approved (2026-10-16) | **Available** |
| 9 | Big Red Tom 14 | Tom | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from a 14-inch tom (Big Rusty's kit): its soft, middle and hard layers each read | Owner: every hit approved (2026-10-12) | **Available** |
| 10 | Big Red Tom 15 | Tom | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from a 15-inch tom (Big Rusty's kit): its soft, middle and hard layers each read | Owner: every hit approved (2026-10-12) | **Available** |
| 11 | Big Red Tom 18 | Tom | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from an 18-inch floor tom (Big Rusty's kit): its soft, middle and hard layers each read | Owner: every hit approved (2026-10-16) | **Available** |
| 12 | Big Red Tom 22 | Tom | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from a 22-inch floor tom (Big Rusty's kit): its soft, middle and hard layers each read | Owner: every hit approved (2026-10-16) | **Available** |
| 13 | Big Red Hi-hat closed | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from a 14-inch hi-hat, closed (Big Rusty's kit): its soft, middle and hard layers each read | Owner: every hit approved (2026-10-12) | **Available** |
| 14 | Big Red Hi-hat open | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from a 14-inch hi-hat, open (Big Rusty's kit): its soft, middle and hard layers each read | Owner: every hit approved (2026-10-12) | **Available** |
| 15 | Big Red Crash 17 | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from a 17-inch crash (Big Rusty's kit): its soft, middle and hard layers each read | Owner: every hit approved (2026-10-12) | **Available** |
| 16 | Big Red Crash 17 sizzle | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from a 17-inch crash with sizzles (Big Rusty's kit): its soft, middle and hard layers each read; its rivets' rattle (`Rattle`) fitted to the takes and its hiss cut where the take is at its floor | Owner: every hit approved (2026-10-12), with its rattle (2026-10-21) | **Available** |
| 17 | Big Red Ride 22 | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from a 22-inch ride on its bow (Big Rusty's kit): its soft, middle and hard layers each read | Owner: every hit approved (2026-10-12) | **Available** |
| 18 | Big Red Ride 22 bell | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from a 22-inch ride on its bell (Big Rusty's kit): its soft, middle and hard layers each read | Owner: every hit approved (2026-10-12) | **Available** |
| 19 | Big Red Ride 19 sizzle | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from a 19-inch ride with sizzles (Big Rusty's kit): its soft, middle and hard layers each read; its rivets' rattle (`Rattle`) fitted to the takes, then tuned by hand | Owner: every hit approved (2026-10-12), with its rattle (2026-10-22) | **Available** |
| 20 | Big Red China 18 | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from an 18-inch china (Big Rusty's kit): its soft, middle and hard layers each read | Owner: every hit approved (2026-10-12) | **Available** |
| 21 | Big Red Stack | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from a stack of three cymbals (Big Rusty's kit): its soft, middle and hard layers each read | Owner: every hit approved (2026-10-12) | **Available** |
| 22 | Big Red Crash 17 choke | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 17-inch crash's chokes (Big Rusty's kit), one strength: its hard reading at every velocity, velocity its level (`Model::struck_at`) | Owner: the crash under a hand "soft and generic washy" (2026-10-16); built from its chokes, approved (2026-10-19) | **Available** |
| 23 | Big Red Crash 17 sizzle choke | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 17-inch sizzle crash's chokes (Big Rusty's kit), one strength: its hard reading at every velocity, velocity its level (`Model::struck_at`) | Owner: the crash under a hand "too washy", "no rattle in the tail" (2026-10-16); built from its chokes, approved (2026-10-19) | **Available** |
| 24 | Big Red China 18 choke | Cymbal | Live | 1–16 | W | China 18's tables | China 18's patch under a hand ([`Grab`]: 150 ms, 110 dB/s to −35 dB, then 40 dB/s), fitted to the kit's china chokes (four takes; 1.2–3 dB from their level over 1.2 s) | Owner: struck hard, approved (2026-10-16); every hit now at that strength, velocity its level (`Model::struck_at`) | **Available** |
| 25 | Big Red Snare 14 sidestick | Snare | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 14-inch snare's sidesticks (Big Rusty's kit, its top microphone): its soft, middle and hard layers each read; then tuned by hand (`docs/hand-tuning-a-drum.md`) | Owner: every hit approved (2026-10-16) | **Available** |
| 26 | Big Red Tom 14 mallet | Tom | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 14-inch tom struck with mallets (Big Rusty's kit, its close microphone): its soft, middle and hard layers each read; its strike then set to its takes' by hand (`docs/hand-tuning-a-drum.md`) | Owner: every hit approved (2026-10-16) | **Available** |
| 27 | Big Red Tom 14 rim click | Tom | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 14-inch tom's rim clicks (Big Rusty's kit, its close microphone): its soft, middle and hard layers each read | Owner: every hit approved (2026-10-16) | **Available** |
| 28 | Big Red Tom 14 brush | Tom | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 14-inch tom struck with brushes (Big Rusty's kit, its close microphone): its soft, middle and hard layers each read | Owner: every hit approved (2026-10-16) | **Available** |
| 29 | Big Red Snare 14 rimshot | Snare | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 14-inch snare's rimshots (Big Rusty's kit, its top microphone): its soft, middle and hard layers each read; then tuned by hand (`docs/hand-tuning-a-drum.md`) | Owner: every hit approved (2026-10-19) | **Available** |
| 30 | Big Red Snare 14 rim click | Snare | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 14-inch snare's rim clicks (Big Rusty's kit, its top microphone): its soft, middle and hard layers each read; then tuned by hand | Owner: every hit approved (2026-10-19) | **Available** |
| 31 | Big Red Hi-hat half-open | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 14-inch hi-hat half open (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand. Its choke group closes it as the open hat's (`Model::close`) | Owner: every hit approved (2026-10-19) | **Available** |
| 32 | Big Red Tom 15 rim click | Tom | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 15-inch tom's rim clicks (Big Rusty's kit, its close microphone): its soft, middle and hard layers each read | Owner: every hit approved (2026-10-19) | **Available** |
| 33 | Big Red Tom 22 rim click | Tom | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 22-inch floor tom's rim clicks (Big Rusty's kit, its close microphone): its soft, middle and hard layers each read | Owner: every hit approved (2026-10-19) | **Available** |
| 34 | Big Red Ride 22 edge | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 22-inch ride struck on its edge (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand, its hiss cut where the take is at its floor | Owner: every hit approved (2026-10-19) | **Available** |
| 35 | Big Red China 18 mallet | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 18-inch china struck with mallets (Big Rusty's kit): its soft, middle and hard layers each read | Owner: every hit approved (2026-10-19) | **Available** |
| 36 | Big Red China 18 brush | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 18-inch china struck with brushes (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand | Owner: every hit approved (2026-10-19) | **Available** |
| 37 | Big Red Hi-hat foot chick | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 14-inch hi-hat closed by its pedal alone (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand | Owner: every hit approved (2026-10-21) | **Available** |
| 38 | Big Red Hi-hat foot splash | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 14-inch hi-hat's foot splashes, the pedal pressed and let go (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand. Its choke group closes it as the open hat's | Owner: every hit approved (2026-10-21) | **Available** |
| 39 | Big Red Ride 19 sizzle edge | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 19-inch ride with sizzles struck on its edge (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand, its rivets' rattle (`Rattle`) fitted to the takes | Owner: every hit approved (2026-10-21) | **Available** |
| 40 | Big Red Snare 14 mallet | Snare | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 14-inch snare struck with mallets (Big Rusty's kit, its top microphone): its soft, middle and hard layers each read; then tuned by hand | Owner: every hit approved (2026-10-21) | **Available** |
| 41 | Big Red Tom 15 mallet | Tom | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 15-inch tom struck with mallets (Big Rusty's kit, its close microphone): its soft, middle and hard layers each read; then tuned by hand | Owner: every hit approved (2026-10-21) | **Available** |
| 42 | Big Red Tom 18 mallet | Tom | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 18-inch tom struck with mallets (Big Rusty's kit, its close microphone): its soft, middle and hard layers each read; then tuned by hand | Owner: every hit approved (2026-10-21) | **Available** |
| 43 | Big Red Crash 17 mallet | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 17-inch crash struck with mallets (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand | Owner: every hit approved (2026-10-21) | **Available** |
| 44 | Big Red Ride 22 mallet | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 22-inch ride struck with mallets (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand | Owner: every hit approved (2026-10-21) | **Available** |
| 45 | Big Red Ride 22 brush | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 22-inch ride struck with brushes (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand | Owner: every hit approved (2026-10-21) | **Available** |
| 46 | Big Red Ride 19 sizzle brush | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 19-inch ride with sizzles struck with brushes (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand, its rivets' rattle (`Rattle`) fitted to the takes | Owner: every hit approved (2026-10-21) | **Available** |
| 47 | Big Red Hi-hat closed brush | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 14-inch hi-hat closed, struck with brushes (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand | Owner: every hit approved (2026-10-21) | **Available** |
| 48 | Big Red Hi-hat open brush | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 14-inch hi-hat open, struck with brushes (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand. Its choke group closes it as the open hat's | Owner: every hit approved (2026-10-21) | **Available** |
| 49 | Big Red Tom 22 mallet | Tom | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 22-inch floor tom struck with mallets (Big Rusty's kit, its close microphone): its soft, middle and hard layers each read; then tuned by hand | Owner: every hit approved (2026-10-21) | **Available** |
| 50 | Big Red Crash 17 sizzle mallet | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 17-inch crash with sizzles struck with mallets (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand, its rivets' rattle (`Rattle`) fitted to the takes | Owner: every hit approved (2026-10-21) | **Available** |
| 51 | Big Red Ride 19 sizzle mallet | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 19-inch ride with sizzles struck with mallets (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand, its rivets' rattle (`Rattle`) fitted to the takes | Owner: every hit approved (2026-10-21) | **Available** |
| 52 | Big Red Snare 14 brush | Snare | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 14-inch snare struck with brushes (Big Rusty's kit, its top microphone): its soft, middle and hard layers each read; then tuned by hand | Owner: every hit approved (2026-10-21) | **Available** |
| 53 | Big Red Tom 22 brush | Tom | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 22-inch floor tom struck with brushes (Big Rusty's kit, its close microphone): its soft, middle and hard layers each read; then tuned by hand | Owner: every hit approved (2026-10-21) | **Available** |
| 54 | Big Red Crash 17 brush | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 17-inch crash struck with brushes (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand | Owner: every hit approved (2026-10-21) | **Available** |
| 55 | Big Red Crash 17 sizzle brush | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 17-inch crash with sizzles struck with brushes (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand, its rivets' rattle (`Rattle`) fitted to the takes | Owner: every hit approved (2026-10-21) | **Available** |
| 56 | Big Red Snare 14 edge | Snare | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 14-inch snare struck on its edge (Big Rusty's kit, its top microphone): its soft, middle and hard layers each read; then tuned by hand, its soft rebuilt from its middle | Owner: every hit approved (2026-10-21) | **Available** |
| 57 | Big Red Tom 18 brush | Tom | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 18-inch tom struck with brushes (Big Rusty's kit, its close microphone): its soft, middle and hard layers each read; then tuned by hand | Owner: every hit approved (2026-10-21) | **Available** |
| 58 | Big Red Hi-hat quarter-open | Cymbal | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 14-inch hi-hat a quarter open (Big Rusty's kit): its soft, middle and hard layers each read; then tuned by hand. Its choke group closes it as the open hat's (`Model::close`) | Owner: every hit approved (2026-10-22) | **Available** |
| 59 | Big Red Tom 18 rim click | Tom | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 18-inch tom's rim clicks (Big Rusty's kit, its close microphone): its soft, middle and hard layers each read; then tuned by hand | Owner: every hit approved (2026-10-22) | **Available** |
| 60 | Big Red Tom 15 brush | Tom | Live | 1–16 | W | Its tables, built when a slot first plays it | Built by the cymbal route from the 15-inch tom struck with brushes (Big Rusty's kit, its close microphone): its soft, middle and hard layers each read; then tuned by hand | Owner: every hit approved (2026-10-22) | **Available** |

Later models take IDs 61 onward in the order they render. Every model built from Big Rusty's kit is
named "Big Red …" on the panel (the owner, 2026-10-21: "All the models from big rusty should be named
Big Red. So I can remember where it came from"); a stored preset keeps its model by ID, never by name.

## The Ringing kick's controls

| Control | Panel name | Moves (`Controls`) |
|---|---|---|
| 1 | Tune | every table's pitch and the noise's rings |
| 2 | Decay | every table's and the noise's decays together |
| 3 | Tone | the tables' low-pass corners, the noise's tilt |
| 4 | Attack | the tables' rise, the contact's level |
| 5 | Velocity | how far the softest strike's controls reach (the velocity morph) |
| 6 | Pitch drop | the glide's depth, both stages |
| 7 | Pitch decay | the glide's time, both stages |
| 8 | Body | the body table's level |
| 9 | Body decay | the body table's decays |
| 10 | Skin | the second skin table's level |
| 11 | Skin decay | the second skin table's decays |
| 12 | Ring | the long ring table's level |
| 13 | Ring decay | the long ring table's decays |
| 14 | Click | the click's level |
| 15 | Noise | the animated filter's level |
| 16 | Noise decay | the animated filter's decays |
| 17–20 | — | unused: exact no-ops, not on the panel |

## The Snare's controls

| Control | Panel name | Moves (`Controls`) |
|---|---|---|
| 1 | Tune | every table's pitch and the noise's rings |
| 2 | Decay | every table's, the noise's and the snares' decays together |
| 3 | Tone | the tables' low-pass corners, the noise's and the snares' tilt |
| 4 | Attack | the tables' rise, the contact's level |
| 5 | Velocity | how far the softest strike's controls reach (the velocity morph) |
| 6 | Pitch drop | the glide's depth |
| 7 | Pitch decay | the glide's time |
| 8 | Crack | the shortest table's level: the stick's crack |
| 9 | Crack decay | its decays |
| 10 | Head | the head table's level, swelling after the strike |
| 11 | Head decay | its decays |
| 12 | Shell | the shell table's level |
| 13 | Shell decay | its decays |
| 14 | Ring | the long ring table's level |
| 15 | Ring decay | its decays |
| 16 | Noise | the animated filter's level |
| 17 | Noise decay | the animated filter's decays |
| 18 | Snares | the wires' level; off at −1 |
| 19 | Snare decay | the wires' decays |
| 20 | Snare return | how late the wires return after the strike |

## The Damped kick's controls

| Control | Panel name | Moves (`Controls`) |
|---|---|---|
| 1 | Tune | every table's pitch and the noise's rings |
| 2 | Decay | every table's and the noise's decays together |
| 3 | Tone | the tables' low-pass corners and the noise's tilt |
| 4 | Attack | the tables' rise, the contact's level |
| 5 | Velocity | how far the softer strikes' controls reach (the velocity morph, through its middle strike) |
| 6 | Pitch drop | the glide's depth |
| 7 | Pitch decay | the glide's time |
| 8 | Body | the body table's level |
| 9 | Body decay | its decays |
| 10 | Overtone | the octave table's level |
| 11 | Overtone decay | its decays |
| 12 | Sub | the beater's low push: the table under the body |
| 13 | Sub decay | its decays |
| 14 | Ring | the long ring table's level |
| 15 | Ring decay | its decays |
| 16 | Noise | the animated filter's level |
| 17 | Noise decay | the animated filter's decays |
| 18–20 | — | unused: exact no-ops, not on the panel |

---

# Event and capability contracts

## The kit's controls (models 6–60)

| Control | Panel name | Moves (`Controls`) |
|---|---|---|
| 1 | Tune | every table's pitch and the metal's rate |
| 2 | Decay | every table's decays and every band's curve, stretched |
| 3 | Tone | the tables' low-pass corners, the metal's tilt |
| 4 | Attack | the tables' rise, the metal's strike |
| 5 | Velocity | how far the softest strike's controls reach (the velocity morph) |
| 6 | Pitch drop | the glide's depth, both stages |
| 7 | Pitch decay | the glide's time, both stages |
| 8 | Lows | table 1 and the metal's lowest bands, their level |
| 9 | Lows decay | their decays |
| 10 | Low mids | table 2 and the next bands |
| 11 | Low mids decay | their decays |
| 12 | High mids | table 3 and the next bands |
| 13 | High mids decay | their decays |
| 14 | Highs | table 4 and the highest bands |
| 15 | Highs decay | their decays |
| 16 | Noise | the metal's noise against its lines |
| 17–20 | — | unused: exact no-ops, not on the panel |

## Same-offset event order

As `mxm-drum-machine`'s brief: at each sample offset the shell hands the DSP one complete event group,
resolved in a fixed order independent of host iteration — CC120 panic; targeted `NoteChoke`;
zero-velocity NoteOn/NoteOff releases; parameter and model changes coherent before triggers;
positive NoteOns reduced to one strike per slot, the winning owner's own velocity; choke groups before
the new outputs (slots struck on the same sample exempt); new note IDs own their per-note tuning.

## Retrigger

The Ringing kick, the Snare and the Damped kick restart: a new strike on a sounding slot restarts
its drum, and the ring it replaces fades over the choke's bounded de-click while the new strike
begins (the owner, 2026-09-30).

**The kit's models ring on** (models 6–21; the owner, 2026-10-16: "If a cymbals is hit it should
sound out until it is done. If weak hit is hit it should just be added. Until the loud initial
cymbal is lower than a new hit. Then it is that which should run out"; "at some point in the tail,
a new sound will be louder. When that happens all sounds should just change to the new sound"). A
hit quieter than the ring is added to it, each in a voice of its own; once a newer ring, past its
first 0.1 s, is 3 dB louder than all the older ones together, they fade over the same de-click, so
a loud ring outlives the quiet hits on it and a louder hit takes over. Summing is never wrong and
cutting is heard, so a close call keeps the rings. Loudness is each voice's own reading of what it
plays, its mean square over 50 ms, and theirs together the sum, quick and dirty (the owner: "a quick
and dirty way to calculate the current loudness of all combined hits"); no table is needed. Power,
not peak: a soft hit's stick spikes above a loud ring's peaks while it sounds far quieter. Twelve
voices a slot; a slot whose voices all ring lets its quietest go. The hits do not interact: a real
stick on a ringing cymbal or head damps and mixes with it, left out as not worth its cost (the owner: "not sure it is worth it").

## Capability

An axis a model does not use is an exact no-op for that model. Changing a slot's model never changes
the host's parameter list. A model's building (its tables) happens off the audio thread, once per
model, shared by every slot; `process()` never allocates.

---

# Recognisability and sign-off

Before final composition, a musician should, without a manual:

1. tell that there are sixteen slots, each a drum of its own;
2. return a slot's every control to the real drum and then make it a sound no drum makes;
3. find Model, Tune, Decay, Tone and Master within ten seconds each;
4. assign two slots to one choke group and say which hit will cut the other.

**Signed by the owner on 2026-09-30** ("signed"): the model selector's domain and catalogue, the per-slot
suffixes and their host names, the seven common controls, the global and route IDs, and Init. They are
permanent from here; later models and controls are added, never renumbered.
