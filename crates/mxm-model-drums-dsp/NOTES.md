# NOTES.md — crates/mxm-model-drums-dsp

The detail behind this folder's AGENTS.md: history, measurements, rationale and worked examples.
AGENTS.md is the contract; this file is the reference it links to.

## Status and sources

Framework-free DSP for `mxm-model-drums`, the collection's realistic acoustic drum and percussion
instrument: realism is the goal, physical modelling one of its tools (the owner, 2026-09-29). The
product contract is `../../plans/plan-mxm-model-drums.md` (`plans/plan-mxm-model-drums.md` in the private archive); the
first version's is `../../plans/plan-mxm-model-drums-plugin-v1.md` (`plans/plan-mxm-model-drums-plugin-v1.md` in the private archive),
its frozen surfaces [`../../docs/briefs/mxm-model-drums.md`](../../docs/briefs/mxm-model-drums.md).

**Status: the plugin's engine, and the P1a spike beside it.** The sixteen-slot engine (`engine.rs`)
plays the one available model, the Ringing kick (`ringing_kick.rs`, the synthesized kick of
`synth_kick.rs` at its tuned reference); the plugin `mxm-model-drums` is being built on it. The
physical side holds one membrane drum voice (batter, optional resonant head, optional snare wires)
and three reference instruments — a kick, a snare, and the snare with its wires off — each fitted by
scored grids against research-only recordings (the plan's revision table holds the fits); they are
reserved in the catalogue (IDs 2 and 3) and play nothing until their controls are mapped.

The method is `research:physical-modelling/physical-modelling-synthesis.md` (§5 exciters and contact,
§6 modes and gains) and `research:physical-modelling/drum-membranes.md` (§2 glide, §3 air loading,
§4 two heads, §5 damping, §6 the strike) and `research:physical-modelling/snare-wires.md` (§2 the
wires' physics, §5 what a reduced model keeps, §7 the method). No existing physical-modelling implementation was
opened, and none may be (`research:physical-modelling/AGENTS.md`, *Don't open existing
implementations*).

## Modules and examples in full

- `src/bessel.rs`: `J_m` by Bessel's integral, `J_m'`, and their zeros, for building membranes and
  cavities only.
- `src/membrane.rs`: the ideal circular membrane's modes: shapes, norms, gradient and mean weights.
- `src/head.rs`: one head: air-loaded modes, internal, radiation and muffle loss and mass (a pillow
  by mode shape), the calibrated glide, footprint-averaged strike gains and the microphone's complex weights.
- `src/striker.rs`: the Hunt–Crossley striker and its one-sample-delay contact loop.
- `src/residual.rs`: the dense band-energy residual above the explicit modes, with a spectral tilt.
- `src/wires.rs`: snare wires — lumped wire groups against the resonant head, the re-contacts' buzz.
- `src/cavity.rs`: the shell's air beyond its uniform compression: the rigid-walled cylinder's
  acoustic modes, driven by both heads' positions and pushing back on their modes. The couplings
  are held as one dense table per angular order and walked a whole row or column at a time.
- `src/drum.rs`: the voice: batter and resonant head coupled by the shell's air and, optionally,
  by radiating together; what the microphone hears, parking and reset.
- `src/reference.rs`: the reference instruments, every value marked measured-from, calibrated or
  chosen.
- `src/synth_kick.rs`: the synthesized kick, a second kick model beside the physical one
  (`plans/plan-mxm-model-drums-synth-kick.md`), built as the drum synth it becomes: separate
  sections — a body (an oscillator with a pitch drop linear in hertz, a two-stage envelope, its own
  drive), a second oscillator, up to 32 partials (the drum's lines: ratio to the body's pitch, level,
  one or two stages, start phase, an own attack for a line that builds up), a band-passed noise click,
  two noise bodies (one or two stages each), the owner's **tables** — up to three wavetables of
  set, editable overtones (ratio, level, start phase), each overtone at a whole multiple of a common
  step so one period loops, each table with its glide in two stages (a slow drop and a fast chirp),
  two-stage envelope and moving low-pass (a subtractive
  synth's oscillator and filter with a drum's overtones; built when the voice is, off the audio
  thread) — and the owner's **animated filter** — white noise
  through third-octave bands whose levels follow a law: a broad band (spectrum, rise, two stages, a
  tilt that darkens it), the strike's contact (a level and a T60 per band) and four rings whose
  centres move. Each band has its own noise (one noise summed across overlapping bands cancelled 12
  dB), and a band's gain is calibrated as `bank_levels` reads it, every band playing, so the voice
  plays the law the analysis fits (`bank_bands`, `bank_levels` and `Bank::level_db` are public for
  that). Each section has its own velocity routes, is off at level 0, and shares only the strike and
  the recording's low cut on the mix. The mix is the sum of the sections rendered alone, which a test
  holds; internal complexity is free, the editor is what stays small (the owner, 2026-09-29). The
  editor's controls are `Controls` — tune, the three waveforms' mix and decays, pitch depth and time,
  attack, click, noise level and decay, tone — each neutral at the preset, mapped onto the engine by
  `Controls::apply`, a pure function (the fit's `ctl_*` settings audition them). Velocity morphs
  them: `SynthKickSpec::velocity` is the controls at the softest strike, and each strike plays the
  preset under `Controls::default().toward(&velocity, 1 − v)` (the fit's `vs_*` settings); the hard
  strike is the preset exactly.
  The tables are shared (`Arc`): a clone, or `at_rate` at another sample rate, plays the same tables
  without building them; `strike_with` strikes under the player's controls, velocity's own reaching
  `reach` times as far (`Controls::scaled`), the two joined by `Controls::and`.
- `src/ringing_kick.rs`: the Ringing kick, the plugin's model 1 — `controls`, the slot's twenty
  general controls onto `Controls` and the velocity morph's reach (the brief's Appendix A: ranges an
  eighth to eight times, off to +12 dB, ±24 semitones; 17–20 unused), `reading`, each control's
  effect in its own unit taken from that mapping (what the panel reads), and `reference()`, the
  tuned patch (see *Local Contracts*).
- `src/engine.rs`: the sixteen-slot engine after `mxm-drum-machine-dsp`'s: trigger groups, choke
  groups, two voices a slot so a retrigger's cut ring fades over 5 ms, three kit LFOs, four routes a
  slot (a hit reads the controls plus their routes and the keyboard's pitch, `SlotPatch::pitch`; Level and Pan follow theirs every sample), the
  outputs through `mxm-part-routing`, peaks and reset. Model IDs are the brief's; an unavailable one
  is silence.
- `src/lib.rs`: the slot count and the Kit notes (36–51).
- `tests/physics.rs`: the plan's §8 physics-sanity row for membranes.
- `tests/engine.rs`: exact idle silence; a slot at zero playing the reference bit for bit and parking;
  every control at its ends finite and under 16; the retrigger's fade and the new hit as if alone;
  the choke group's fade, and the open hi-hat closed under its `Close`; controls 17–20 exact no-ops; routes as source times amount, and Level's
  amplitude law; unavailable models silent; reset at once; the general controls' stated reaches;
  a silent engine's rest rendering what its samples one by one render, live and frozen.
- `tests/synth_kick.rs`: the synthesized kick's laws on synthetic signals, its sections'
  separateness, the animated filter playing its law as the analysis reads it, a table playing its
  overtones rounded to its step and joining its period without a step, the controls neutral at
  the preset and moving what they name, and velocity moving them as far as the strike is soft.
- `examples/model_drums_synth_kick_cost.rs`: what the synthesized kick costs to play, each section
  alone and together (a voice of three tables and the animated filter: about 1.0 % of one core at
  48 kHz, from 2.3 % once the filter worked its law out every 256 samples after the strike's first
  50 ms and stopped running bands 100 dB under the strike's loudest; one filter stage a band instead
  of two saved a further 0.16 % and cost 3–7 differences a layer, so two stay; building the voice 24
  ms).
- `examples/model_drums_engine_cost.rs`: what the sixteen-slot engine costs as the plugin plays it,
  at 48 kHz in release (2026-09-30): idle 0.1 % of one core (1.0 % before silent slots were
  skipped), one slot hit every 0.5 s 1.2 %, sixteen together 18.4 %, sixteen retriggered every 0.1 s
  26.6 % (two voices a slot through each fade, and the filter's law worked out every 32 samples
  through each strike), every control at +1 no dearer. With three models a slot (2026-10-09): idle
  0.4 %, one slot 1.6 %, sixteen together 19.0 %, retriggered 27.4 %, every control at +1 19.0 %.
- `examples/model_drums_p1a.rs`: the P1a renders and per-strike report.
- `examples/model_drums_velocity_sweep.rs`, `model_drums_wire_sweep.rs`, `model_drums_kick_sweep.rs`:
  the fit grids for the snare body, the wires and the kick; `model_drums_residual_probe.rs`,
  `model_drums_wire_probe.rs`, `model_drums_kick_parts.rs`: probes that isolate one part.
- `examples/model_drums_glide_check.rs`: the glide against Wagner's measured snare, read at the strike
  and over the measured 340 ms window.
- `examples/model_drums_kick_fit.rs`: the kick's corpus fit (the plan's revisions 22–23) — each real
  kick's own settings and each of its listening points fitted by the cross-entropy method, every
  candidate judged by the listener against the layer's real takes; `baseline` reads the reference
  kick against every drum, `--set axis=value` probes one setting, `--from-fit` goes on from a saved
  fit (`fit-named.tsv`, by name), `--freeze` holds settings, `--drum a+b` fits one drum's sessions
  as one drum, and `page` writes a local listening site from saved fits. `render` is the fast loop
  of fine-tuning (mxm-drum-machine's `docs/drum-model-fitting.md` §7): one layer's takes read once, each `--try` read
  against them in seconds; `force` prints the beater's contact force through the strike.
- `examples/model_drums_kick_synth_fit.rs`: the synthesized kick fitted to a recorded kick by the
  same ruler, one rung of the plan's ladder at a time (`--rung N` searches that rung's settings and
  every earlier one's, holding the later ones off); `render` is its fast loop, `page` its listening
  page. `export` writes a tuned patch as `ringing_kick::reference()`'s body and `reference` checks
  that function against the patch (both need `--from-fit`). `analyse --layer N --take K` reads the
  whole patch from one take, no search: the listener's
  modes linked into tracks (`mxm_listening::resynth::tracks`) give each line's first law, phase
  coherent across the windows; the lines whose bands overlap are fitted together to the take's
  waveform in their band (analysis by synthesis, the body with its glide, a thump line beside it);
  what they leave is read in the filter's own bands (`bank_levels`) and the filter's ring law fitted
  from 8 ms, then ring and contact together over every reading, each reading counted as far as its
  window resolves its band. It writes `fit-named.tsv`, and `lines.wav` / `remainder.wav` beside it.
- `examples/kick_fit/mod.rs`: the kick fits' shared machinery, included by each fit with `#[path]`
  (the manifest and takes, the listener's reading and cost, the cross-entropy search, the comparison
  room, the fast loop, the listening page, the shared options) and `tune`, a parallel bisection of
  named settings (each round renders one point per thread across the setting's interval and keeps the
  best point's neighbours; settings one after another, passes repeated while the loss falls; never
  worse than its start) — the fast way to polish what a search leaves, where hand sweeps were slow. And
  `step_search`, the owner's method (mxm-drum-machine's `docs/drum-model-fitting.md` §7): from a first try measured off
  the takes, each setting one step to each side, the closer side kept or the step halved, passes
  until one brings nothing — the fits' `steps` mode and the default search.
  `--bands lo,hi` and `--window lo,hi` focus the cost on one part of the sound (a reading counts when
  its band and window overlap them; one without either always counts), so one element of a voice is
  fitted against what it makes, holding the others. `--kit FILE` hears a render with the kit it was
  recorded in, for the comparison only (resonators at the sympathetic snare's and toms' pitches with
  their decays, driven by the render, and the snare's wires as noise following them; `tune-kit`
  finds their coupling levels with the voice held); without it nothing changes, to the byte. A voice gives only what differs,
  through `Voice`: its setting's layout, its layers' velocities, the room's level and a raw render.
  Moving it out of the physical fit left that fit's renders, pages and seeded searches byte-identical;
  a change here must do the same, or say what it changes. It never holds a `main.rs`, which would make
  it an example of its own.

## Laws, measurements and their history

The rules in AGENTS.md *Local Contracts*, with the revision, the measurement and the reason behind
each.

### Labelling and the laws used

- **Every constant is labelled for what it is.** In a reference instrument it is *measured-from*
  (cited), *calibrated* (the measured quantity named) or *chosen*. In a law it is *published*, with
  the research section, or *derived*, with the derivation in the module's doc comment. No kick drum
  was measured in any document the research obtained, so the kick's values are chosen.
- **Published laws:** air mass loading, the quadratic internal loss, the two heads' air spring on
  their mean displacements, the energy-driven glide with Berger's constant calibrated down (§2.4).
  **Derived here, each stated where it is used:** every mode's baffled radiation loss (closed back,
  and the dipole law for a head open behind), the two heads' mutual radiation (the two-source law),
  a pillow's loss and mass by mode shape and its loss on the dense residual, the contact solved
  within the sample, the residual's steep input, the closed-cylinder air spring constant, the
  microphone as each mode's retarded Rayleigh integral with its gradient share, the dense residual, and the dense head's resistance at the contact (its values
  calibrated to the measured stick force and contact). **Chosen stand-in:** the residual's drive grows
  with the local strain under the tip, for the upward energy and local stiffening a linear head does
  not have; it is calibrated to a wires-off snare's brightness against velocity. The research page lists the close perspective as
  unverified; it stays derived until a measurement settles it.

### Listening points and the kick's corpus fit

- **A listening point is a label of the recording, and it sets signs, not only distances** (the
  plan's revision 22; the owner: the kick's inside microphone "sounded very different"). Heads count
  inward as positive. Inside the shell (`mic_inside`) both heads' inward motion comes towards the
  microphone: a strike starts as a compression and both heads add. From the front, the resonant
  head is near and the batter, heard through the drum, pushes the other way (`batter_mix` negative);
  from the beater side, the resonant head does (`resonant_mix` negative). The defaults, `batter_mix`
  1 and `mic_inside` false, are the outside sign every render before revision 22 used, so they are
  bit-identical. A recording's absolute polarity is its microphone's wiring: a fit matches each
  listening point's sign to its takes' first swing.
- **The kick's corpus fit is judged by the listener** (`examples/model_drums_kick_fit.rs`). Its loss
  is `compare_to_set` against each layer's real takes: every reading's difference beyond the takes'
  own spread, in thresholds, capped at eight and weighted by salience, and a penalty for a reading
  the takes hold and the render lacks. Two lessons are built in. A kick's glide read in a 40 ms
  window holds two or three periods and swings hundreds of cents between takes, so only what lies
  beyond the spread counts. The late 2–8 kHz level on a kit's kick microphone is the snare's wires
  and the room (kit bleed); bleed only adds, so the late high frequencies (the texture readings, the
  spectral median and centroid from 60 ms) count one way, where the render holds more than the takes
  (left out altogether, a fit gave the model 18–21 dB more than any take). A difference counts as
  `8·ln(1 + u/8)` thresholds, growing slowly but still pulling: a hard cap at eight left a rest pitch
  50 % off costing what 10 % off did, and the fit never retuned. Renders are matched to the takes'
  body loudness, and a drum's batter starts from its takes' fundamental while it is loud (the lowest
  strong line at 10–60 ms), not their late rest.
- **One drum recorded in several sessions is fitted as one drum** (`--drum a+b`, the plan's revision
  23): every setting shared except what changes between recordings — each session's pillow, its
  velocities and its microphones. Big Rusty's damped and undamped kick fit as one drum better than
  as two, and the undamped session's pillow went to nothing on its own: a pillow is a setting of one
  drum, which is what presets from few models need.

### Pillows, and the laws the kick's fine-tuning found

- **A pillow damps by mode shape** (`HeadSetup::muffle_spread`, the plan's revision 22). A damper
  touching a head in one place takes the axisymmetric modes fully; each pair with nodal diameters
  keeps one orientation with its node through the damper, which rings on, and the head's one
  orientation per pair takes a share of the loss between the two. A share of 1 is the uniform muffle
  every render before it used, bit-identical. A pillowed 24-inch kick's fundamental falls about 30 dB
  in its first 60 ms while its (1,1) and higher lines ring about a second: its late rest pitch is the
  surviving (1,1), and a fit that read it as the fundamental tuned the whole drum a fifth high. The
  part of a pillow that moves with the head adds its mass the same way (`HeadSetup::muffle_mass`,
  0 in the references): the tension is set from the head's own tuning, so the pillow lowers what it
  touches. Big Rusty's two sessions need none (the plan's revision 23).
- **Laws the kick's fine-tuning found, each off in the references** (so every render before
  them is bit-identical; `plans/plan-mxm-model-drums-kick-alike.md`), each with its test:
  - *A pillow damps the dense residual too* (`DrumSpec::residual_muffled`): the residual stands for
    the head's dense upper modes, nearly all with nodal diameters. Without it a pillowed kick carried
    20 dB more 1.6–6.4 kHz at 30–150 ms than its takes.
  - *The contact solved within the sample* (`DrumSpec::implicit_contact`, `striker.rs`): read one
    sample late, the force chased the head's yielding patch and chattered at a fixed number of samples
    per swing — 43, 85 and 161 turns in one felt contact at 44.1, 96 and 192 kHz — and a lossy felt
    nearly doubled its own peak force.
  - *The residual's steep input* (`DrumSpec::residual_steep_input`, `residual.rs`): a two-pole
    band-pass let a felt beater's slow push into every band at 6 dB an octave, so a kick's top rang
    through the whole contact; the force now reaches each band at 12 dB an octave, as the law says.
  - *The port as a Helmholtz resonator* (`DrumSpec::port_radius_m`, `port_damping`,
    `port_heard_m`; 0 keeps the static `port_relief`): the air in the hole is a plug the shell's
    pressure moves and that relieves it. The pillow does not touch it, so its ring outlives the
    heads' — Big Rusty's damped takes hold their 25–50 Hz octave within a few dB of the fundamental's
    and past it (−23 dB at 80 ms against −40). Outside the drum it takes from the heads below its
    resonance, as a ported box does.
  - *A filled shell loses as it is compressed* (`DrumSpec::air_loss_s`): a pillow filling part of the
    shell is a porous absorber, so the pressure gains a lossy part in the compression's rate — a
    dashpot on the heads' breathing alone. With the port's resonator the full air spring lifted Big
    Rusty's breathing member 11–17 dB over its takes at 100–200 Hz; a loss time near 1 ms holds it.
  - *A filled shell's air slows* (`DrumSpec::shell_fill`): in a porous fill the compression tends to
    isothermal, so the air spring softens by up to 1/γ and the cavity's modes drop by up to √γ. An
    18-inch shell's first axial mode moves from 375 Hz towards 317 Hz, where Big Rusty's damped takes
    hold their strongest resonance above 300 Hz; it removed the model's resonance differences.
  - *A pillow that lets go* (`DrumSpec::pillow_resistance`, `pillow_stiffness`, `pillow_preload_m`,
    `pillow_at`, `pillow_patch`): a one-sided spring and dashpot on a patch of each head, pressing only
    while the head bulges into the shell. It roughened Big Rusty's body as the takes' is roughened but
    traded as many differences as it removed; off in every fitted setting so far.
  - *How much of the force's instantaneous share is heard* (`DrumSpec::direct_share`, 1 in the
    references): the share, derived for a stick's crack, made a felt kick's first push nearly as loud
    as its swing back; Big Rusty's takes hold it 7 dB under. A drum-type value while the corpus says
    whether it is one constant.
  - *The microphone's low cut* (`DrumSpec::mic_low_cut_hz`, 0 in the references; the fit's
    `low_cut_hz` per listening point): a microphone and its preamplifier pass no steady pressure, so
    no take holds the net push of a head driven into the shell. The model's output did — Big Rusty's
    damped kick carried a mean 31 dB under its RMS where the takes' lie 60–70 dB under — and its first
    half-cycle stood as high as the swing back. A second-order Butterworth high-pass on the output at
    the recording's corner; 25 Hz took Big Rusty's three layers from 25, 24 and 34 established
    differences to 24, 20 and 32 before anything was retuned. A per-recording setting, as the beater
    is.
- **Two heads may radiate together** (`DrumSpec::mutual_radiation`, 0 in the references, so every
  render before it is bit-identical; the plan's revision 23). Like axisymmetric modes of the two
  heads share a mutual resistance `sinc(kL)·√(R_b·R_r)`, the two-source law, symmetric and never
  more than the heads' own, so the pair stays passive (`tests/physics.rs` holds both). The member
  that breathes loses about twice one head's radiation; the member whose heads move in and out in
  turn hardly radiates and rings on. Revision 21 took the whole-drum form out of the snare, whose
  recordings lose both members alike; a kick's heads are tuned alike and its recordings hold pairs of
  lines a few hertz apart, one dying in under a second and the other ringing five to seven. The kick
  fit sets it per drum until the corpus says whether it is one constant.

### Wires

- **The wires' contact is read between the free motion and the kick** (the plan's revision 21):
  the heads `rotate`, the wire groups `drift`, then `Wires::step` reads the contact from where both
  stand and kicks both. Until revision 21 it closed a sample late, as the stick's contact still does
  (`research:physical-modelling/physical-modelling-synthesis.md` §5.3); wires resting on or pressed
  onto the head stay in contact, and the lag held a snare at −33 dB indefinitely. It is still not
  the SAV scheme the snare-wire page recommends (§7.5); a contact loss of 5 s/m went unstable on a
  hard strike, and the fits stayed at 2.
- **The wires' buzz follows what they do now** (revision 21). Each landing after a flight of at
  least 0.5 ms drives it by its impact speed (`impact_gain`, optionally capped at
  `impact_saturation_mps`), beside the contact force's high frequencies; a group's share of the
  drive ramps in over its first `randomised_after_returns` landings; wires may rest on the head
  (a zero gap) or be pressed on (a negative gap, counted from rest so the drum at rest is still).
  With wires held off by a gap and a buzz that stored 0.6 s of hiss, a snare's wires fell silent at
  about 400 ms and its late buzz was a smooth decay; the recordings' keep slapping, in clusters, as
  long as the head rings. `tests/physics.rs` guards both (`resting_wires_keep_slapping_after_gapped_ones_stop`,
  `preloaded_wires_come_to_rest`).
- **The model keeps its full band; brightness a user can EQ away is not cut** (the owner, revision
  21: "The user can do that themselves with an EQ if the want. But they cannot get it back if it is
  never there"). The picked snare's buzz runs 2-18 dB over its recording above 6.4 kHz; a low-pass
  at 8 kHz matched it and was removed. Fix what an EQ cannot: the physics, the timing, the balance
  between parts. The buzz's top cannot be shaped by its tilt or top band anyway: each half-octave
  band's skirt falls only 6 dB an octave, so the lower bands' skirts set it.
- **The wires' late contact is kept inside its stability limit** (revision 20). Its stiffness
  k·α·δ^(α−1) may reach half of 4·m_eff/dt² (the wire group and the head at the contact in
  series). Past that compression the law continues as a straight line, and the Hunt–Crossley loss
  at most doubles the force. A slack resonant head had let the wires sink deep enough to blow up.
  The research's SAV scheme (`research:physical-modelling/snare-wires.md` §7.5) remains the full
  answer. `tests/physics.rs` guards the case (`wires_under_a_slack_resonant_head_stay_bounded`).
- **A wire group's return counts only after a real flight** of at least 0.5 ms (`wires.rs`). Contact
  chatter during the head's push counted as returns ran the buzz's ramp to full within the push.

### The order of forces, the glide, the microphone, radiation and the cavity

- **A force that depends on both heads' positions is read after their free motion** (the plan's
  revision 19). Each sample: both heads `rotate` (free motion), the shell's air force is read from
  the positions that leaves, then every force is applied with `kick`. Read before the motion and
  applied after it, the air spring's force lagged by a sample and fed energy in. The cap on
  internal loss had hidden that gain; with a 2 s loss and no cascade it grew a snare to 10⁴ times
  full scale. `tests/physics.rs` guards it (`a_long_ringing_pair_of_heads_does_not_gain_energy`).
  The stick's contact, one-sided and dissipative, keeps its one-sample delay; the wires' no longer
  does (below).
- **The glide keeps each mode's action** (the plan's revision 20). A tension change slow against a
  mode's period keeps E/ω, so a retuned mode's amplitude goes as ω^(-1/2). Keeping its displacement
  added energy on every rise, and on a slack head the energy the glide reads fed its own rise, up to
  the frequency ceiling. The glide is also capped at an octave (`GLIDE_MAX_RATIO`).
- **The microphone hears each mode through one complex weight** (the plan's revision 20): the
  retarded Rayleigh integral over the head, with the gradient share from the same integral's
  normal derivative, applied as a phase turn of the mode's phasor. It replaced static weights
  through one low-pass at `c/(2πR)` and a point-source proximity term, which heard a close
  microphone's asymmetric modes 4–23 dB short and lifted the lows as if the head were a point. A
  head pushed into the shell sounds as a rarefaction first, as 46 of 70 recorded snares do.
- **Every mode radiates** (revision 20): the exact baffled radiation of its shape, not a piston's
  for the axisymmetric modes only. The drum's radiation scale is a per-drum calibration on the modes
  with a mean displacement, each head radiating alone. The whole drum as one small source (a damper
  on both heads' net volume velocity) was built and rejected in revision 21: it keeps the (0,1)
  member whose heads move together ringing for seconds, where recorded snares lose both members at
  nearly the same rate. `head::tests::modal_radiation_meets_the_small_piston` pins the small-`ka`
  limit.
- **The shell's air has modes, not only a spring** (revision 21, `cavity.rs`). Each rigid-wall
  cavity mode is an oscillator driven by both heads' displacements projected on its shape, read
  between the heads' free motion and their kick, and it follows the same drift, one pressure, kick
  order. Kicked with one pressure while the heads felt another, the cavity lagged a sample and grew
  a snare to +160 dB within 0.25 s. The cavity modes' own damping is chosen at 0.2 % (the walls'
  boundary layers); at 1 % the batter's (1,1) ring, heavily loaded by the cavity's air, died two to
  three times faster than any recording's.
- **The forces' direct share of the heard acceleration is low-passed at the top explicit mode**
  (revision 21). Heard sample by sample it passed the stick's first contact step to the microphone
  as a click 18 dB over any recording's content above 5 kHz; left out, it took the struck
  membrane's early pressure pulse with it.

### The striker

- **The stick's contact is calibrated at `mode_ratio_limit` 9.** At 20× the contact rattled
  against the top modes (revision 20); recalibrate the contact patch before raising it.
- **A strike meets the head where it is.** The striker reads the head's current displacement and
  velocity at the strike point, and mode gains apply at the modes' inputs, so a re-strike, a roll or
  a moved strike point behave physically (`tests/physics.rs`). After a bounce the tip flies free for a
  window longer than the measured re-contacts, so the head can meet it again; a strike's reported
  contact is its span, re-contacts included.

### The Damped kick

- **Built, then its soft and middle strikes set by ear** (2026-10-09). The build read Big Rusty's
  damped 24-inch kick (layers 2, 8 and 13 of 14, four takes each) into four tables: the body (70 Hz,
  T60 80 ms), its octave (140 Hz), the beater's low push (39 Hz) and a long ring (87–186 Hz, 0.3 s);
  26 established differences on the hard layer, which the owner called "very good". The soft
  layers: "too many overtones. Too sharp and attack and perhaps a little too long decay", and
  "too many overtones can also just be noise spectrum". Against all four takes, the soft render
  held 10 dB too much above 1 kHz in its first 10 ms, 5 dB too much noise above 400 Hz at
  10–40 ms, and fell 30 dB in 162 ms against 82–109.
- **A softer strike, not more search.** The build's soft step search starts from the hard strike's
  controls in small steps, so it never reached a strike this soft: its tables' attacks are about
  1 ms, which the attack control only scales. `vs_attack` 0.12 put the onset's highs in the takes'
  range; the noise's level −6 dB and the long ring's and the noise's decays left at the hard
  strike's (the build had stretched them 1.6–2×, likely after the kit's snare ringing on in the
  recording) brought the rest in: 46 → 39 established differences on the soft layer.
- **The middle strike.** The middle takes fall 20 dB in 24–26 ms, as the hard ones do (24–36), the
  soft ones in 52–56: a pillow damps a medium strike as much as a hard one. A line from hard to soft
  gave the middle 48 ms; `Middle` at velocity 0.5, its decays 0.87 of the hard strike's, gives 26 ms,
  the soft strike's decays re-solved so the soft layer renders as before, sample for sample. The
  listener counted more differences on that middle (41 → 46), weighing the recording's slower
  tail; the owner's ear decided ("good enough", and "you are chasing diminished returns").

### The Ringing kick and the engine

- **The Ringing kick's reference is tuned, and approved to ship.** It is the tables' patch tuned by
  listening against Virtuosity's hard kick, which the owner made the kick's reference and Init
  (2026-09-30; `plans/plan-mxm-model-drums-plugin-v1.md` revision 2); its softest strike was made
  again with the tune read from the recordings, the owner's choice by ear (2026-10-09: "No change in
  pitch with velocity"; `plans/plan-synth-snare.md` revision 12). No partial is followed, so
  nothing in it is Roland US 11,127,387's per-partial envelopes; its three tables are what the kick
  needed, not a limit (the owner, 2026-10-09: "There are no rules for how to get it to work. Just
  that we should not break the patents. Everything that works is fair game. more waveforms, mor
  filters etc."). It changes only by the fit tool's `export` from a patch the owner has approved,
  and its `reference` mode must then show the function
  within −100 dB of the patch at every velocity (it reads −110 to −119). Its values are six figures of
  the patch, kept as tuned (the tables' Q is the patch's 0.7071, not 1/√2). `OUTPUT_TRIM` is measured:
  the hardest strike at zero alone peaks at −1 dBFS, the drum machine's plane.
- **The engine's realtime shape.** `Engine::new` builds the kick's tables and every slot, and
  `set_sample_rate` rebuilds the voices at a new rate with the tables shared: both allocate and run
  where the host allows, never in `process`. `trigger_group`, `choke`, `process_routed` and `reset`
  allocate and free nothing. A silent slot is not rendered, routed or metered (the owner, 2026-09-30:
  "skip the silent slots"), and the LFOs' values are worked out only where a sounding slot's Level or
  Pan, or a hit, reads them; their phases move every sample. The slots live on the heap (two voices a slot, about half a megabyte in
  all, overflowed a test thread's stack).

- **Big Rusty's kit in the plugin, and models built on demand** (2026-10-16; the owner: "add them
  to the model-drums so I can play them"). Every approved hit's build was found by rendering the
  candidate builds and matching them, gain fitted, against the audio the owner approved (−89 to −123
  dB apart: the same sound) and copied to `target/approved/`; the fit's `export-spec` wrote each as a
  model module, every field at full precision (Rust's `Debug` of the spec is a struct literal but for
  the references a patch holds), its output trim measured. Nineteen models, a cymbal's tables
  about 27 MB, made the plan's §5 due: the engine's `ModelLibrary` builds a model where a slot first
  asks (a quarter of a second each, all sixteen in four), its tables shared, and lets go of one no
  slot plays.
- **The kit's hits ring on** (2026-10-16). The owner, playing the crash loud and then almost at zero
  velocity: "the sound of the loud running loud crash goes completely away. That is not how a real
  cymbal would react. The quiet hit would come on top of the loud one." A slot's two voices had
  cut each ring a hit found. A cymbal or a head is near enough linear that two strikes ring as their
  sum, so a kit hit quieter than the ring takes a voice of its own and is added. The owner then set
  the rest: "a tails runs to 0 and at some point in the tail, a new sound will be louder. When that
  happens all sounds should just change to the new sound", so once a newer ring is louder than all
  the older ones together they fade over the 5 ms de-click; a ride in even eighths hands over hit to
  hit rather than piling up. He offered a loudness table over the drums, or "a quick and dirty way
  to calculate the current loudness of all combined hits": the second it is. Each voice reads its
  own output's mean square over 50 ms, the real level under the slot's controls, and the older
  rings together are the sum of theirs (rings that do not line up in phase). **Peak first, and it
  failed:** the owner, "If I press 8+ loud notes
  and the a few soft ones, the loud stops ringing out". Reproduced in the player (a host-test probe:
  loud crash hits, then three at 0.15 to 0.45, cut the ring 2–10 dB where they should only add): a
  soft hit's stick spikes above a loud ring's peaks while it sounds far quieter. Read as power, the
  spike counts for its few milliseconds: 19 of the probe's 24 cases then only added, but a hit at
  0.3–0.45 on a tail 0.16 s old still cut it 1–5 dB, its first 50 ms louder than the tail and its
  ring then below it. So a new ring may take over only past its first 0.1 s, and only 3 dB louder
  than the older ones together: summing is never wrong, cutting is heard, a close call keeps them.
  Then the probe's fast cases (eight loud hits 40–90 ms apart, too close for one to take over) filled
  eight voices, and the soft hits pushed loud rings out (0.3–1.6 dB); at twelve voices every case
  is within 0.3 dB of only adding, the measurement's noise; a louder hit takes over within 0.2 s.
  When all twelve ring the quietest goes. A kit voice ringing costs 0.5–2.9 % of a core
  (`examples/model_drums_engine_cost.rs`: a closed hi-hat or a snare about 0.5–0.7 %, the cymbals
  about 2 %, the floor toms up to 2.9 %), a silent one nothing; a voice is 55 kB, its tables shared.
  The stick's damping of the ring it lands on is left out (the owner: "there would be interactions,
  but not sure it is worth it"). The Ringing kick, the Snare and the Damped kick still restart
  (2026-09-30).
- **The china's choke is a grab; the crashes' are built from their chokes** (2026-10-16,
  2026-10-19). Big Rusty's chokes are one velocity layer of four takes. Read against the same
  cymbals left to ring, each is the cymbal's own hit near its middle velocity, then the hand: the
  crash's at 220 ms, the sizzle crash's 140–170, the china's 200–240, the rides' 180–330 (their
  chokes are edge hits). A `Grab` is the approved cymbal's patch under a hand: the voice falls fast
  to a knee, then slowly, the faint ring left under the hand, 10 dB and more over the recordings'
  floor (−91 dBFS) until 1.2 s, ring and not hiss. Its four numbers were fitted by rendering the
  free cymbal through the engine (`model_drums_engine_render`) and applying the grab's gain in a grid
  search: the china 150 ms, 110 dB/s to −35, then 40 (1.2 dB rms from the takes' level over 1.2 s).
  A single fall had matched to 0.4 s and then fallen 40 dB too far. The owner approved the china's
  struck hard; the crashes' grabs kept their free cymbals' wash ("soft and generic washy", against
  "much more metallic" takes; the sizzle's "wrong overtones", "no rattle in the tail"), so they were
  built by the cymbal route from their own takes, one strength (below), and approved 2026-10-19.
- **A choke group closes the open hi-hat, not cuts it** (2026-10-17). The owner, playing the kit:
  "the choke on the open hihat is very sudden. It does not sound natural. I think there needs to be
  a tail that goes into the closed hihat." The group's de-click ended the ring in 5 ms, about
  7,000 dB/s. Big Rusty's kit has no take of a ringing hat closed by the pedal (its "return" takes
  are the pedal's own noise), so the close is the closed hat's own damping: the cymbals clamped
  as the closed hit's are. Its takes' lows and highs (the grab's one-pole split at 500 Hz), 5 ms
  frames, fall 6 dB in 10–40 ms (the stick's attack), then from 12 dB under the peak the ring
  alone: the lows 120 dB/s to −28 dB, then 25; the highs 125 dB/s to −22, then 45, each fitted to
  the median times to fall 6…36 dB further (5–14 ms rms). Against the open takes' 2–9 dB/s, the
  loosely closed 53–80 and the tightly closed and foot chick 150–200, over their first 36 dB.
  `Model::close` holds it, a grab from the cut on (`SlotVoices::close`); a ring without one, or a
  host's NoteChoke, still ends through the de-click. The owner, playing it: "sounds good now". The
  half-open hat (model 31, 2026-10-19) closes the same way, the one pedal (`HIHAT_PEDAL`).
- **A choke plays its one recorded strength** (2026-10-16). The owner approved the China 18 choke
  struck at 0.9 and heard it at 0.6 "ringing at a lower pitch": the cymbal's softer readings ring
  lower, and a choke's takes are one strength. `Model::struck_at` strikes the voice at that
  strength every time and lets velocity set only the level, 16 dB down at the softest (the built
  chokes' softest layer, their takes 16 dB down). The crash and sizzle crash chokes built from their
  own takes read their soft and middle layers as those takes 16 and 8 dB down, the tone the hard
  reading's (`target/hand/days/2026-10-16-chokes/one_strength.py`), and play struck at 1, the velocity
  the build gives its hard reading.
- **A sizzle cymbal rattles** (2026-10-19). The owner, on the sizzle ride mallet and sizzle crash
  brush: "high frequency sizzle that goes in and out on the original. Like 1hs amplitude
  modulation", then "sizzle or metallic rattle", heard on every sizzle cymbal, those approved as
  "good enough" too. Read in 4–16 kHz, 5 ms frames about a 1 s running median (`drum_gate.rattle`):
  the takes fall a little and jump back 3–5 dB within 20 ms, 0.3–6 times a second, the level
  scattering 0.6–2.3 dB; every model scattered 0.3–0.5 and never jumped. The jumps move together
  from 3.5 kHz up and deepest at the top (correlation with 8–16 kHz 0.4–0.8 at 4–8 kHz, 0.66–0.89 at
  16–22 kHz; under 2 kHz 0.0–0.3, the modes beating apart), and go on through the ring, 1–8 a
  second down to 10 dB over the takes' floor. `Rattle` is shot noise on the bands over 2.6 kHz
  (Poisson kicks, each between half and one and a half times its lift, falling back exponentially,
  risen over 3 ms, about its mean, deeper by octaves to 1 at 10 kHz), a reading each; fitted per
  strength by simulating it on the model's own bands (the guide, "The sizzle cymbals' rattle").
  Its draws are each strike's own, from SplitMix64 seeded with the rattle's settings too: from the
  patches' one shared seed every sound's first kicks fell in step. The light brush strokes' takes
  do not rattle, and theirs is off.
- **The articulations the owner approved on 2026-10-19 and 2026-10-21** (models 29–36 and the
  built crash chokes in 22 and 23; then 37–60, and the sizzle crash's and sizzle ride's rattles in 16 and 19): each drum whose
  every row he approved, its build found by rendering it through the fit's `page` mode and matching
  each strength to the page's audio, onset-aligned and gain fitted (−110 dB or further), then stored
  in `target/approved/` and exported by its own folder's fit (`export-spec`). The drums with a row
  still marked stay on the page until every row passes; their approved rows' audio is kept beside
  the site. The hi-hats that ring open, the foot splash and the open brush among them, close as the
  open hat does (`Model::close`).
- **What `clap-validator` found** (2026-10-16), each with a probe beside the kit's tests:
  - *A host's audio thread can be small.* A strike built the patch's copies on the stack: under
    controls, read at its velocity, under the controls again, each 11 kB with a cymbal's metal, and a
    kit model's strike needed 128–256 kB (`tests/kit_stack.rs`). `Controls::apply_to` and the
    voice's own working copies (`at`, `work`) took it under 16 kB, every render bit-identical (the
    kick, the snare B and the crash rendered before and after, byte for byte).
  - *Long work does not go on the host's background thread.* Built there, the kit crashed the
    validator's parameter fuzz with an access violation and no message: a host unloads the plugin
    after destroying it, and a build still running in it then runs on unmapped code. The builds
    went on the plugin's own thread, joined when the plugin is dropped, and the fuzz passed (35 of 35,
    release and debug).

### Speed work

- **Speed work leaves every render bit-identical** (the plan's revision 21). A layout change keeps
  each sum's terms and their order: loops may run side by side (every wire group's contact point in
  one pass over the modes, a cavity order's modes a row at a time), and a dropped coupling may
  become an exact zero, but a sum is never split or reassociated. Check it by rendering the
  reference kick and snare and a fine-tuning row before and after and comparing the files byte for
  byte. Anything that changes the output, such as fewer cavity modes, is a model change: at a
  1.5 kHz cavity top the kick's octave levels moved up to 9 dB, because the high cavity modes load
  the heads together even far off resonance.
- **What a sample costs, and where it went** (2026-10-25; the owner: "Why is it using so much CPU?
  3-5% for a single sound. 20% for that grove"). Timed on one core, a voice alone and through the
  engine: a kit voice 70–310 ns a sample (0.3–1.5 % of a core), the engine 70–90 ns over it. A
  voice's silent sections already returned at once; the time went in what sounds (the metal's
  fourteen bands, read twice between two readings, and the tables through their low-passes) and in
  what every sample worked out again: each section's attack, constant from the strike, and every
  section's loudness, needed only to park. And a slot asked each of its twelve voices whether it
  sounded, several times a sample, sounding or not: sixteen kit slots idle cost 177 ns a sample.
  Now a slot keeps whether a voice sounds (set by a strike, kept by every sample, cleared by a
  reset), a voice sets its attacks at the strike and reads its sections' loudness only once its
  output is that quiet, and the partials' sum is skipped when none sounds: bit-identical (every
  model at three strengths and two control settings, and every model through the engine, struck
  under its own ring and choked, byte for byte), a voice about a quarter less, the idle kit 30 ns,
  a full kit with one kick ringing 458 → 237 ns.
- **A voice parks under −100 dBFS at its output** (2026-10-25, the owner's word on the cost: "do
  them all"). It parked once its output and every section's own level were under 1e-7 (−140 dBFS,
  the sections before the patch's output gain, about −115 for the kit): a kick hit hard still ran
  at 12 s, its ring under −100 dBFS from 5.2 s; the toms to 10.5 s, under −100 from 5.5. Both are
  read at the output now, at 1e-5: the kick stops at 5.3 s, the toms at 5.4–5.9, the hats as
  before, and the cymbals, still ringing to −100 dBFS at 12 s, as before. Not bit-identical: only
  what lies under −100 dBFS changes. A section rendered alone parks once it alone is that quiet, so
  the sections now sum to the mix within 1e-4 (`the_mix_is_the_sum_of_its_sections`).
- **The synthesized voice's samples in single precision** (2026-10-25, its own commit, so the
  owner can hear and see the difference against the one before). Measured on one core, with
  subnormals flushed as the plugin flushes them, ns a sample, double then single: the kit's
  models about 167 → 147 (the crash 167 → 146, the ride 166 → 146, the stack 168 → 153), the
  closed hat 41 → 37, a full kit with one kick ringing 235 → 215; the synthesized models a little
  slower (the Ringing kick 151 → 164, the TWF snare 104 → 116, the Damped kick 89 → 97), their
  envelopes' falls now read across precisions. Without the flush single was the slower, up to four
  times (the TWF snare 104 → 394): its fading values reach subnormals eight decades sooner. Every
  model at three strengths and two control settings sits 101 dB or more under its double render
  (median 139 dB, rounding); the engine's renders 122 dB. First converted whole, the falls in
  single too, the sizzles were 53 dB under: the rattle's sum relaxing by 0.99998 a sample, and the
  tables' and the metal's slow falls, rounded to a rate up to 0.4 % off, which over a long tail is
  a fraction of a decibel. Those stay double (`AGENTS.md`).
- **Where a kit voice's time goes, and why a host's meter reads more** (2026-10-25; the owner: "I
  still cannot understand what is using that much cpu on these drums. It is basically a 5 vco
  synth with a filter and envelopes"). Each section alone over a hit's first two seconds at 0.8, ns
  a sample: every kit model's metal 100–133 of its 125–159 (the closed hat's 47 of 51), its four
  tables about 31; the synthesized models' bank 114–153 of 140–168. The metal's cost is its reads:
  fourteen bands, each a cubic read of its 2^17-sample table, stepping 1.14–1.71 samples, two
  reads while a strike between two readings crossfades their sets (the crash's metal 122 at 0.8,
  72 at 1.0). Through `process()`, Init's other slots idle, one kick is 1.2 % of a core back to
  back and 1.5 % at a host's rhythm (480 frames, then asleep), the same with another thread
  streaming 128 MB and without the subnormal flush. MXM Player's meter read that kick 1.5–3.9 % and
  the 8-bar groove up to 21 %; on the i9-13900K a kick pinned to an efficiency core costs 2.5–2.7 %.
  **The efficiency cores are not what the meter reads** (2026-10-26, counted in the player: each
  callback's core): cpal registers its thread with MMCSS as an "Audio" task, and Windows ran it on
  the performance cores for all but 1 of 2000–3000 callbacks, in front and minimized alike; under
  sixteen other busy processes 1–19 % of them, the same as MMCSS's "Pro Audio" with the process
  opted out of power throttling, which moved neither the cores nor the load (Open Studio's groove
  9.1–9.7 % mean, 18–24 % at most, either way). What the meter reads is the voices' own work.
- **The metal's bands read side by side** (2026-10-26, the owner's "do 1 and 2"): each band's four
  points and place first, then every band's cubic in one loop over sixteen lanes, which the
  compiler runs four bands an instruction, then the sum in band order; a table is empty or whole,
  so its points need no bounds check. Bit-identical (every model at three strengths and two
  control settings, and every model through the engine, byte for byte). The kit's models at 0.9,
  ns a sample over a hit's first 3 s, subnormals flushed as the plugin flushes them: median
  150 → 111 (the kick 150 → 110, the crash 146 → 106, the closed hat 35 → 27); the synthesized
  models, whose time is their bank, as before. In MXM Player, Open Studio's groove
  9.1–9.2 % → 7.4 % mean, 18–19 → 15.4–15.7 % at most. Every read still served from the first 4 kB of
  its table cost the same: the reads' work, not memory, is the cost. **A band read only while it
  could be heard was measured and left out**: not read under half a 24-bit step for all fourteen
  together, a hit cost 0–19 % less on the drums and nothing on the cymbals, which ring audibly
  through their twelve seconds; at the voice's park level, −3 % over every model's hit. Either
  changes the output (by one rounding at full scale, or under −100 dBFS), a model change, so
  neither is in.
- **The bank's bands filter side by side, and its law works out once a plan what no band changes**
  (2026-10-26, the owner: "then look into the filter bank"). Each sample draws the noise of every
  band the law still runs, runs both band-passes of all thirty-two lanes in one loop, then sums in
  band order; a band the law has let go keeps its filters' state, picked by bit mask, as a band not
  run does (a `bool` choice kept the loop from vectorizing and saved nothing). The law
  (`Bank::level_db`, which the fit tools call too, and `BankRun::plan` through the same `LawAt`)
  works out each ring's moving centre, rise and stages, the broad band's and the wires' rise,
  stages and tilt, and the contact's rise once for every band, each band's octave and contact band
  once at the start. Bit-identical, as above. ns a sample at 0.9 over the first 3 s, subnormals
  flushed: the Ringing kick 161 → 97, the TWF snare 115 → 79, the Damped kick 97 → 57; the kit's
  models, which have no bank, as before. In MXM Player, Disco Floor's groove (all three)
  6.8 → 6.0 % mean, 14.0 → 11.1–11.7 % at most. **Time a voice with subnormals flushed**, as the
  plugin runs it: unflushed, the Ringing kick's sections other than its bank read 74 ns, flushed
  29.
- **A silent engine rests a stretch at once** (2026-11-04; the owner: "Every cycle counts").
  Through the plugin's `process` at 48 kHz, both layouts, silence cost 1.03–1.16 % of a core: about
  half the engine's walk of every sample (each slot's model and silence, the LFOs' phases; 0.53–0.60 %
  alone), half the plugin's hundred smoothers around it. Now, while no slot sounds and every
  smoother is settled, the plugin rests to the next event or its 64-sample block's edge, and the
  engine moves only what a silent sample moves: each slot takes its model, and the LFOs' phases
  advance sample by sample (an `f64` phase does not jump exactly). Silence costs 0.08–0.13 %: Init
  never struck, sixteen `Off`, and Init 30 s after every slot rang. Bit-identical
  (`a_silent_engine_rests_as_it_renders`; the plugin's `a_silent_kit_rests_what_rendering_every_sample_makes`).
  Of what is left, the LFOs' steps are 0.033 %, the same stepped three side by side, since the
  kit's `Lfo::advance` divides and takes a `fract` each step; the rest is each block's reading of
  the discrete settings and the smoothers' check.

## Fine-tuning a drum, in full

- **Making a drum sound real is fine-tuning, by [`docs/drum-model-fitting.md`](https://github.com/mxm-audio/mxm-drum-machine/blob/main/docs/drum-model-fitting.md)
  §7, not fitting** (the owner, 2026-09-25: "Remember there are instructions in the dox for what you
  should look out for when fitting these models", "Finetuning, not fitting").
  - A corpus fit places each drum's settings and the shared constants. Its score is not a verdict on
    the sound.
  - From there, work §5's order: onset, sweep and rest pitch, decay, balance. Read each of the
    owner's phrases through §7's tables, *Acoustic drum models in particular* first, and measure it
    as a profile per window.
  - **Run the listener first.** `listen site <site>` (mxm-tools' `crates/mxm-listening`) writes what differs on
    every row, ranked by audibility and in the owner's words, and `listen compare --set` reads a render
    against every round robin of its layer; read the reports before asking the owner what a sound
    does, and before a page goes to them.
  - Serve the comparison site in the guide's §2 format with `ab_serve.py`, so the owner can draw on
    the four views, and run `ab_resonance.py` and `ab_residuals.py` before they listen (all three in
    mxm-drum-machine's `crates/mxm-drum-machine-dsp/tools/`).
  - `ab_residuals.py` takes each row's pitch from `mxm-drum-machine-dsp`'s `model.rs` by row id. On a
    model-drums site that hands a row some drum-machine voice's pitch, and its pitch checks
    (harmonics, strongest partial, early pitch) are then wrong or skipped. Call its `check` with the
    site's own rest-pitch table (revision 21 reported flags from the wrong table before this was
    found).
- Measure with mxm-drum-machine's `docs/drum-model-fitting.md` tools, not with local metrics. Every drum's realism
  target is research-only acoustic references. **Only the kick** is also measured beside the 909
  bass drum, and only for impact. The owner's clarifications of 2026-09-24: kicks should sound like
  real kicks with the 909 bass drum's power, not like a 909, and no other drum is compared with a
  909. That rule is the acoustic models'; the drum-machine models the owner asked for on
  2026-10-25 (`plans/plan-drum-machine-models.md`) take their own machine's recordings as the
  standard at their hardest, and their softer strikes from how the approved models change with
  velocity ("I dont believe that 808 and 909 machindes changes timbre based on velocity").
- **Good enough in a mix is the bar** (the owner, 2026-09-27: *"The drums will be used in a mix with
  other things and effects etc on them. There is no point it getting too accurate with a single
  drum. They must just be good enough."*). A drum is finished when it holds up beside its recording
  and in a mix, not when every reading matches one hit; stop at differences near the owner's
  thresholds (mxm-tools' `crates/mxm-listening`, calibrated locally) rather than chasing them.
- **Owner listening is the last gate, not a tuning loop** (the owner, 2026-09-24: *"Why are you making
  me judge such unfinished work? It is a waste of time"*). Bring a render to the owner only when the
  fitting tools show it inside the reference ranges on all three of: the attack, the ring's spectral
  shape over time, and the change from soft to hard. Until then, iterate against the measurements.
- **Measure and model every strike, not only the loudest** (the owner, 2026-10-11: *"it is not
  enough to measure and model the loudest sound only"*).
  - The cymbal route read only the hardest layer and made the softer ones from it with the
    velocity's controls: one tilt and four group levels over all fourteen bands. The hard hits held
    ("basically ok, with a few caveats"); the soft and middle ones did not ("off pitch/resonance",
    "more muddy", "the original is ringing better").
  - Measured on Big Rusty's cymbals: the open hi-hat's soft 273–638 Hz rang 14–20 dB over its take;
    the ride's soft 117–273 Hz about 10 dB over, its 12–19 kHz about 20 dB over at the strike. A
    struck drum's balance between its bands, its resonances and its ring move with the strike.
  - So a build reads every layer it models. The cymbal route reads the softest and the middle takes
    band by band (`MetalSofter`, `twf_build::metal`'s `softer_reading`), and the voice blends the
    readings by velocity; the velocity's controls no longer reshape the metal.
  - Before a page goes to the owner, check the soft and middle hits against their own takes, not
    only the hardest: a fix measured on the hard hit alone moved the soft ones little, or the wrong
    way, and the owner heard the same faults again.
  - **Each layer rings its own tone** (the owner, 2026-10-12: *"you are constantly missing the
    'pitch' part on all of them. Mainly on the soft and medium versions. I think it is the balance
    on the tone and not so much that the pitch is wrong per se. It is also visible on the
    spectrograms"*). The band levels matched while the takes' strongest narrow lines at 0.8–5 kHz,
    standing 25–50 dB over their floor, were 15–45 dB weak or missing: every layer's band tables
    held the hardest take's partials, and above 2 kHz scattered them at random pitches. A soft
    strike rings clean lines where the hard one is noise. So each softer reading carries its own
    partials, floor and exact lines (`MetalSofter`'s tone, `twf_build::metal`'s `read_tone`), the
    voice builds a set of band tables for each and blends the two either side of a strike's
    velocity, and the exact lines' last places go to the kept lines standing furthest over the
    floor, anywhere. Of each hit's 14 strongest lines over 0.3–3 s, the models of the nine cymbals
    lacked 2–13 by over 10 dB; after, 0–4.
  - **A table's levels, T60 and lowpass stay as read** in the hardest layer's step: stepped by the
    listener, which read tone as octaves to 0.7 s, the crash's 546 Hz table rose 4.6 dB and its
    lowpass an octave, and its soft hit's 500–1000 Hz rang 5 dB over its take's from 0.3 s on.
  - The listener now reads each span's lines (mxm-tools' `tone.line_level`, `tone.ring_octave`):
    a ring with as much in each octave at other pitches is no longer heard as the same ring.
- **The build drafts and the gate checks; the sound is tuned by hand** (2026-10-13). The owner,
  after the second page of the kick, snare and 18- and 22-inch toms: "Perhaps the automated way is
  the wrong way to go?", and agreed to the change. Every hit on that page had passed the gate, and
  the owner heard faults in each; no single reading of the listener's separated the hits approved
  from the hits noted (below); and each automatic tuning step moved its own measure and broke
  another: fitted with the bands silent across its 71–1164 Hz span, the snare's strike table boomed
  10–20 dB over its take at 50–76 Hz through 320 ms ("This doesnt sound like a snare anymore"), and
  a floor read from its slowly falling ring cut that ring 16–35 dB from 640 ms ("no real
  ressonant body"). The hits approved, the 14- and 15-inch toms and the Ringing kick, were tuned
  closely, not by the whole loop.
- **Hand-tuning reads the strike in the time domain, and its findings are written down as found**
  (2026-10-14; the owner: "remember to write all these methods and findings down"). The loop, the
  readings (`tools/drum_hand.py`) and Big Rusty's kick and snare as worked examples are in
  [`docs/hand-tuning-a-drum.md`](../../docs/hand-tuning-a-drum.md). Why the time domain: the owner's
  notes on both drums' attacks ("lacks punch", "something in the low end", "the attack is still
  somewhat softer... a low frequency thing") were about the first 10–40 ms below 200 Hz, which no
  band window resolves; overlaid, the kick's thump came 3.5 ms early and died in one cycle where its
  take glides from 120 to 31 Hz over 35 ms, and the snare's first swing was half its take's. Why the
  gate's click is high-passed (`drum_gate.py`'s `STRIKE_HZ`, `STRIKE_S`): read from the bare first
  3 ms, the kick's tick, 13–14 dB over its take's click on the middle and hard hits, read within
  2 dB, and the snare's, 3.5–7 dB over, read 1–4 dB dull. The build's strike steps
  (`twf_build::metal`'s `HIGHS_S`) still read the old way. Why late texture as well as level (the
  owner, 2026-10-16, on the soft snare: "a very long tail that is not in the original... You ar not
  mistaking the noiise for a very long decayl?"): its bands' late points were read from the take's
  late power, a wash of wires, room and noise (peak over median 7–12 dB from 1 s), and played it
  as their lines (14–19 dB), as loud and heard as a ring. Tuned so, every hit of Big Rusty's kit was
  approved on 2026-10-16 ("im happy"), its kick and snare by hand, after the automatic build's two
  pages without one approval.
- **Big Rusty's drums take the cymbal route** (2026-10-12; the owner: "now the rest of the rusty
  kit"). Their first builds (2026-10-10, the drum route, never reviewed) read 15 of 18 hits at
  another pitch than their takes and lacked up to 24 of each take's ringing lines: up to 32 lines
  in four tables, each softer hit the hardest under the velocity's controls, and a fundamental
  grouped by its first fall (the 14-inch tom's 96 Hz in a table dying in 0.32 s, where its take's
  rang 1.9 s after a fast first 100 ms). The cymbal route reads every layer and rings many lines;
  as read, the six drums lacked 0–3 lines a hit, as two takes of a hit differ by 0–13. What a drum
  asked of it, each now in `twf_build::metal`:
  - **Bands cut with smooth edges.** Cut as brick walls, a band's response spread the strike over
    the whole take, 30–60 dB over a drum's ring half a second on: the snare's middle take read its
    76–117 Hz 40 dB down at 1.5 s where it falls 81, and rang on 24–44 dB over it (`EDGE_SHARE`).
  - **Each table's lines at each layer** (`MetalTone::tables_db`): a table read whole followed its
    loudest line, the 14-inch tom's soft table rising 15.8 dB with its 96 Hz and its 405 Hz 24 dB
    over the take; read line by line, every octave stood within 4 dB through 0.6 s.
  - **Lines under the bands, and bands from 25 Hz.** The undamped kick's strongest line rings at
    48 Hz for 0.09 s, and its take's loudest content is a 31 Hz line with a T60 near 3 s, which the
    line reading's short windows did not resolve; from 50 Hz nothing played either, and matched in
    loudness the rest rang 10–15 dB over (`UNDER_SHARE`, `LOW_EDGE_HZ`; the kick and the 22-inch
    tom hold 29–70 % of their power under 50 Hz, every cymbal under 0.2 %).
  - **A table rings no longer than its lines do late** (`late_tail`, `LATE_SHORTER`): the kick's
    72 Hz table held its read T60's 8 s cap past 3 s, where its take's had gone.
  - **The strike's lines in a table of their own** while one is left (`STRIKE_SHARE`), with their
    phases: scattered over the bands, the snare's first swing, its head's push and return peaking
    at 3 ms, came apart into noise peaking at 10 ms. The listener's counts over the six drums, as
    read: 1501 without, 1469 with; the hard layers, whose long lines then share three tables, a
    little worse.
  - **The lead line's table glides** as the drum route's did (the 22-inch tom's).
    **The glide is held to the lead's own mode track** (2026-10-13): where it misses a window's
    reading by more than the listener's same-mode span (3 %), it is fitted to the track. Fitted to
    the waveform with the lines about it, the 22-inch tom's 45.1 Hz glided 30 % over 326 ms, the
    fit's limit, where its track reads 45.9, 44.9 and 45.1 Hz from 60 ms; the table glided whole,
    and its 78–156 Hz lines, steady in the take, swept over 85–170 Hz, 18–28 dB over it, and the
    hits rested at 88–95 Hz for the take's 45. Fitted to the track, the glide is never more than
    the one read: read from 60 ms on, a fast glide's weight all but vanishes, and its slope alone
    ran to 3·10⁸ over 3 ms.
  - **Each layer is met against its take in a render of the patch** (2026-10-13, after the owner's
    "Why do you only find out when I tell you?"). Each part was read right alone and the sum was
    not: the kick's 85.9 Hz, read with its 87.0 Hz neighbour through a 0.4 s window, rang 7–13 dB
    over its take on every strike; its strike's table, its lines read at the strike through its
    broadband first windows, left the hard thump 6 dB weak, and matched in body loudness the whole
    hit then rang 7 dB loud, in every octave; its tick, a peak reading, clicked 13 dB over the
    take's highs above 2 kHz that the bands and the strike's table already played; and a lone exact
    line rang its band's whole power at 92.6 Hz, 30 dB over. The render is matched to the take
    once, over the ring, before anything moves: matched again on every pass, a part carrying most
    of the ring never reads louder for being raised. A table gone by the window's start is not met
    there (the snare's 41 Hz, ringing 0.125 s, rose 90 dB and drowned the hit). Read the same way in
    the render and the take, a pair the window cannot part is met as the pair. An exact line is
    met alike, by its own trim (`MetalTone::exact_trim_db`), which moves it after its band is scaled
    to its curve; one still ringing 10 dB over the take on the last pass is taken out. Met by its
    read level, a line moved its band's others the other way, the band being scaled to its curve
    whatever its lines: a line turned down alone kept its band's power (the kick's lone 92.6 Hz rang
    it all, 30 dB over), and the snare's soft 61, 63 and 75 Hz, dropped, left theirs to its 52 and
    66 Hz, 16–20 dB over. Dropped on every pass, the kick lost 16–26 exact lines a layer,
    its 31 Hz among them; given to the band's floor, a line's power rose between the lines left, and
    the kick's soft and middle hits lost six to nine of their 239–709 Hz lines into it; so did
    reading how far a line stands over its neighbours, where the take's lines crowd and are each
    other's neighbours. A band's level is
    not met so: its power holds lines and noise, and matched as a power, the kick's middle 429–689
    Hz band, mostly noise where its take's is lines, came down 12 dB and lost its 447–476 Hz lines,
    and the snare's softer bands rose to ring their scattered partials 16–20 dB over.
  - **The strike: its table's tones first, then the bands' strike met, then the tick, then the
    tables' and bands' rise** (2026-10-13, after the owner's notes on the second page of the kick,
    snare and 18- and 22-inch toms: "like a carboard box in the beginnig", "mainly noise", "the
    attack is too noisy", "far too much click and too little body", "a biuv sound in the attack").
    - *The strike table is fitted with the bands' strike silent in its range*, so its tones fill
      the take's lows themselves: fitted against the bands as read, their noise filled them first,
      and the 18-inch tom's hard strike table went to its limit, 20 dB down.
    - *The bands' strike is met in a render*, their curves' first points (0, 2, 7, 20 ms), each band
      read alike in the render and the take and only ever lowered. A band cut from a whole take
      spreads a narrow band's energy tens of milliseconds either way, and read so from the take
      alone, its first points took in the louder ring after the strike, which the model then played
      from its first sample: the 18-inch tom's soft and middle strikes stood 3–10 dB over their
      takes in every octave from 250 Hz through the first 3 ms. Met both ways, its middle bands rose
      up to 36 dB where the render read under the take, and the strike clicked 17 dB over.
    - *Where the highs are still over with the tick off, the strike softens*: each octave doubles
      its tables' rise, as the strike's hardness does (`Controls::attack`: `vm_attack` at the
      middle's velocity, `vs_attack`, the hardest's tables' own attacks; the hardness reaches a
      metal patch's tables alone), and lowers the bands' first point 10 dB, the 2 ms point left, so
      they rise into the strike; three octaves at the most. Risen over 1 ms, the 18-inch tom's 41 Hz
      table and its strike's 152 Hz each played as much of the soft and middle strikes' highs as the
      takes', and the hits clicked 7–9 dB over. Lowering the bands' first two points 6 dB an octave
      instead, as the hardness lowers the contact, dulled the middle strike, its first 20 ms'
      centroid 90 Hz where its take's is 131 (the owner heard "a biuv sound in the attack. Very
      short pitch decay"); started at their strike's level, the bands stepped on, and the soft
      strike, its tables risen 8 times slower and its bands met, still clicked 8 dB over.
  - **The recording's hiss is taken out of the bands** (2026-10-13, the owner on the soft kick,
    snare and 18-inch tom: "this sounds like you have recreated som recording hiss on the model").
    Each band's floor is the quietest quarter-second of the take's last second; a point is read
    less four times it, and one within that is silent. Every take's 4–16 kHz falls under 1.3 dB
    over its last second, a floor of hiss, and every model sat within 6 dB of it, the approved
    toms too, the kick's and the snare's to their ends; the hiss swings 2–5 dB over a second, and
    read as the last half-second where it stood flat, the 18-inch tom's 3.5–8 kHz bands still rang
    5–10 dB under it through the first 1.5 s. The gate holds the model's highs 10 dB under the
    floor from half a second after the take comes down to it (`drum_gate.py`, `FLOOR_UNDER_DB`): on
    its own, since a second take carries the same hiss.
  - **No single reading of the listener's separates the owner's verdicts** (2026-10-13). Over the
    17 hits judged (6 approved on the 12th, 11 noted on the 13th), each reading's size beyond the
    takes' own was ranked by how far the noted hits stood over the approved: the best, the
    attack's spectral median, put the approved's largest at 8.9 thresholds and half the noted hits
    under it; balances read directly (buzz against body, the middle against the low end, the
    thump's peak and time, 10 ms octave levels through the attack) stood as far off on the
    approved toms. So a note gets a check for what it names, not a threshold fitted to the
    verdicts.
  - **The strike's highs are matched by the body's loudness**, as the gate matches them: matched
    over the ring, the 18-inch tom's soft hit read its highs 3.9 dB under the gate's reading.
  - **Each layer's rest pitch is met by the listener's own rule** (2026-10-13), on the render as
    the gate reads it: the lowest believed mode within 12 dB of the strongest over 160–400 ms. Met
    at 0.6 s, the undamped kick's middle 56 Hz was its ring's strongest mode by the listener's mode
    reading, 4.9 dB over its 71 Hz, where the take has none and a spectrum of the window put it 15
    dB under; the hit rested at 56 Hz for the take's 71, and the snare's middle at 129 for its
    take's 217. Where the render's rest pitch sits more than 3 % under the take's, its lines within
    3 % of it come down 3 dB a render; where it sits over, its lines at the take's come up; six
    renders at most. Only where the layer's first two takes agree on it, as the gate holds a hit to
    a pitch: the kick's hard takes rest at 56.1 and 71.7 Hz, its soft at 51.3 and 71.5, and held to
    the first, its hard 56 Hz rose 9 dB. It is met last in the layer, after the strike's steps:
    met before them, the kick's middle rested at 71.5 Hz, and at 56 once its strike's table (−7.3
    dB) and tick (+14.1 dB) were set.
  - **The render is matched to the take again once its tabled lines are met**, before its exact
    lines: matched as it was before them, the undamped kick's hard 86 Hz having come down 7 dB, its
    exact lines read low, rose, and its 173.0 and 173.6 Hz rang together 10 dB over the take's
    174.9.
  - What the build still drafts apart from its takes, each tuned by hand for Big Rusty's kick and
    snare ([`docs/hand-tuning-a-drum.md`](../../docs/hand-tuning-a-drum.md)): a strike's low end
    through its first 40 ms (its bands read through the strike's smear, its strike table without
    the take's glide); a tick at 0 ms where a drumhead's contact peaks milliseconds later; a lowest
    mode split between a table and an exact line at random phase; and the late bands read from a
    wash. The 15-inch tom's 91 Hz, which leads its take's first 0.3 s, is weaker than its 96 Hz in
    the soft hit, and the tom was approved so.
- **Fit calibrations across the corpus, not one drum** (the owner, 2026-09-25, on overfitting; the
  plan's §4.9).
  - A drum type's shared physics constants take one value for every recording of that type.
    Radiation, the glide constant, the loss law and the cascade are such constants.
  - Each recording gets only its own physical settings: tunings, damping, head thickness, strike
    point, microphone and depth — and, for a kick, its beater: mass, stiffness and felt
    (`plans/plan-mxm-model-drums-kick-alike.md` §4, approved by the owner on 2026-09-28). This list
    came from the snare, whose stick was measured; no kick beater was, a kit's pedal and beater differ
    from recording to recording as its tuning does, and the parent plan's §4.5 makes the implement a
    strike axis.
  - A layer's velocity comes from its takes' loudness (mxm-drum-machine's `docs/drum-model-fitting.md` §7), not from a
    fit: the kick fit's `--map-velocity`.
  - Before a value lands in `reference.rs`, check it on drums held out of the fit.
  - A constant that has to move from drum to drum is missing physics, not a setting.
  - Each recording's listening point (inside, batter side, front, under the wires) is a label of the
    recording, never absorbed into the drum's settings (§4.6).

## The twf-resolver: the solve on the parts (2026-10-22)

Named by the owner, 2026-10-23: "call it the twf-resolver" (`examples/twf_build/solve.rs`, the fit's
`solve`, `build --solve yes`).

The owner, on the automatic build: "you must have found out a lot about how to measure samples and
make new TWF models. Can you improve the automated model generation with all the new knowledge?";
on the first plan, "My sense is that this method is VERY brute force. Is it possible to make the
measurements and test more targeted"; on six drums solved, "It has improved immensely"; then "We are
using a lot of CPU hours on this", and the solve moved from Python into the fit.

- **Why levels.** Of 455 hand versions of Big Rusty's articulations, the changes made over and over
  were levels: 311 of 332 changed exact-line trims lowered (median 10 dB; raised by the build to fill
  the gate's "lacks", they were the bells and dings), softer readings' tables down by `stable`
  (60 versions), the tick down (21 of 23), the hiss cut (about 62 runs), `late:` where a take rings
  on, and whole curves brought to the take after a loud part moved the loudness match.
- **The parts add up.** Rendered alone, a layer's parts summed to the whole within -77 to -130 dB of
  its peak on four drums (the sizzle crash brush's rattle the loosest); a band's stem moved by its
  envelope's ratio met its render within -100 dB; the grid's cells from the parts' products met the
  whole's within 0.001 dB (median) where the take sounds. An exact line rendered alone by difference
  did not work: a trim moves its band's calm start (`calm_starts`), and the difference was two
  realisations of the band, 3 dB over it. Lines are projected from their band's stem instead.
- **Line groups.** Fitted one by one, close lines under a fast band took opposite amplitudes (the
  snare edge's soft bands 1 and 3: lines 7 and 2.5 dB over their bands), and the solve predicted its
  late cells 130 dB louder than they rendered. Grouped by what the band's ring can part, they hold
  their band's energy (+0.1 dB at most).
- **The match fixed.** The model is compared at one level, read at the solve's start and never
  moved by it. Free, the solve lowered nearly everything and let the match lift it: the snare
  edge's, the 18-inch tom mallet's hard and the 15-inch tom rim click's soft matches moved 30-43 dB,
  and their renders missed by more than the builds. A few dB of freedom were enough to make the
  loudest part a volume knob (below, *Pitched drums*).
- **The level is the loudest cells', not the body's loudness.** It is the median, over the take's
  cells within 20 dB of its loudest, of take less model. Read from the body's loudness, it was one
  part's: the Tom 18 mallet's middle reading held its body table's 285 Hz line 71 dB over the hard's
  balance, 33 over the fundamental; the body's loudness was that line's, and compared 34 dB down,
  the line read right and all else 30 dB short. The solve raised 62 band points to their cap and
  cut the line 8 dB: "a 'Du' sound in the attack and not much else. More of a bongo drum" (the
  owner, 2026-10-22). Compared at the cells' level (-15 dB), its 250 Hz attack fell to the approved
  patch's -41 dB and its body met the take's, misses 12.8 to 8.8 (approved 8.7). The closed hi-hat
  brush's soft reading read -21.7 dB by its body, -2.8 by its cells.
- **Lines cut deep, and held 3 dB over the take at most.** A lever lowers its part up to 80 dB: the
  closed hi-hat brush's soft reading held a 1280 Hz table line 73 dB over its take from 0.1 s, which
  40 dB left ringing ("still has a slight high pitched ringing"). Let stand 6 dB over the take
  beyond the takes' difference, its 1673 Hz exact line stayed 9 dB over, 21 over its band, through
  the strike ("a sound of hitting a cymbals cup in the attack"); 3 dB now.
- **Rust against Python** (misses, the cells beyond 1.5 dB of the take, dB; build, Python, Rust): the
  closed hi-hat brush's soft 14.5, 6.0, 4.9; the sizzle ride mallet's hard 4.2, 4.0, 2.7; the 15-inch
  tom rim click's hard 4.9, 4.3, 2.0; the sizzle crash brush's middle 16.2, 7.2, 9.1; the snare edge's
  middle 24.8, 18.5, 23.5; the 18-inch tom mallet's hard 18.4, 13.7, 16.9. The port counts every part
  in every band over its strike's first 0.2 s (counted only where it rings, the 18-inch tom
  mallet's strike read 6-13 dB weak at 22-224 Hz) and a miss past 20 dB in proportion (a cell no
  level reaches pulled the whole sound up through the match). Per drum, 23-55 s all in (a 10 s
  cymbal 48 s), against 2.5-5.5 min for stems written and solved in Python.
- **Pitched drums** (the owner, 2026-10-22: "it solves cymbals really well, but some of the drums
  with more pitch are off. Like Tom 18, mallet and Tom 15, rim click soft and medium"; "Python and
  rust has the same problem"). The 18-inch tom mallet's hard hit lost its 61 Hz body: the solve cut
  its body table's line 20 dB and its 60.6 Hz exact line 34, its strongest line at 160-400 ms became
  154 Hz, and the soft hit's fell to 59 and 52 Hz. Put back at the solution, the body line cost the
  objective 9,098, nearly all at 9-18 kHz, nowhere near 58 Hz. Two things drove it:
  - *the match as a volume knob*: a pitched drum's body is its loudest part and sets the match, so
    cutting it lifted every band under the take (the highs) at the cost of one change; held to 1 dB
    by a penalty the match still moved 3-5 dB. Fixed, it cannot;
  - *the strike's click*: the body table starts near a cosine's peak (phase 1.52 rad) with a 1 ms
    attack, and its first 2 ms stood 30-44 dB over the take at 4-18 kHz; its level was the only
    lever on them. The approved patch keeps the click 20-32 dB over: the first `ONSET_S` = 5 ms are
    left to the strike (2 ms only, the rim click's 2-5 ms raised its attack and sank its ring 5 dB).

  With both, the hard hit's 61 Hz at 160-400 ms stands at -12 dB (the build's -10, the approved -9,
  before -24) and every strength's strongest line is the take's 61-62 Hz; the rim click's hard and
  middle hits sit within 1-2 dB of the approved at their lines. The cymbals' misses rise 0-1.5 dB:
  the misses figure is body-matched, which a free match fits. A solve costs less (the Tom 18 mallet
  20 s against 25): the match is no longer read at every step.
- **The pitch slack.** A line within a semitone of a third-octave edge splits between two cells by
  its pitch, which the solve cannot move: the Tom 18 mallet's body glides to 58 Hz where its take's
  rings at 61-63, and its 45-56 Hz cell read 5 dB over (8 in the approved patch). Each cell's
  tolerance adds how far its take's level moves with the band a semitone either way. Without it the
  solve made 288 edits on the Tom 18 mallet against 267 and raised three soft lines to the +6 dB
  cap; on the rim click 189 against 144.
- **Lines read where they sound.** A line's check reads the take within 10 dB of the line's own
  peak in each window, not at its written pitch: the Tom 18 mallet's body table, written 58.3 Hz,
  sounds at 62.6, 61.9 and 59.9 Hz over the three windows (its glide).
- **The take's hiss is taken out, and the soft tails fall** (the owner, 2026-10-22, on the Tom 18
  mallet's soft hit: "it has a weird rising noise in the end"; "the recording hiss is also cheating
  you. Could you not do a fft analysis of the noise from the end of the samples (reverse) and find
  out what is that hiss"; on the sizzle crash brush's: "sound like the moise has seepd into the
  model"; "It is a recurent problem with the soft notes"). Big Rusty's takes are 16-bit FLAC, and
  their ends hold the export's shaped dither: 1.1 steps RMS, 8-10 sample values in the last 0.3 s,
  the same in every file whatever the drum's level (8-16 kHz -95 dBFS, 4-8 kHz -103, 2-4 kHz -110).
  The ride's 17 s takes hold it still from 1.4 kHz up, its third-octaves -125, -116, -108, -99 dBFS
  at 1.6, 3.2, 6.4 and 12.8 kHz. A soft hit peaking at -40 dBFS sinks into it 50 dB down.
  - Compared with the whole take, the solve raised late band points to their +15 dB cap to meet the
    dither: the snare edge's soft hit in 13 places, the Tom 18 mallet's in 6, the rim click's in 4.
    The gate's rule (the model 10 dB under, 2-16 kHz only, half a second after a take with 1.2 s of
    floor comes down to it) reached none of them.
  - Each band's hiss is its last 0.5 s, read backwards from the end. A band still falling there,
    beyond twice what its frames' own noise makes of a still band, is the drum's, and the hiss lies
    under it by half a second's fall; stretched over 2 s, a noisy slope read 6 dB under the dither
    at the Tom 18 mallet's 6 kHz.
  - Added to the model, the hiss stopped the raises, but a model at the hiss's own level read only
    3 dB over the take, within its tolerance: the sizzle crash brush's soft 8 kHz held flat at the
    dither to 4 s. Now the model is compared with the take less its hiss, and where the take stands
    within 3 dB of its hiss (taken out of a cell that close, the hiss's own error read as a drum 5
    dB under it), the model stands 10 dB under the hiss and under the drum's fall carried on from
    its last two cells clear of it, no deeper than 40 dB under the hiss. A level line was not enough:
    held 10 dB under it the model stood level, a noise all the same, where the approved soft tails
    fall on; a fixed rate would not do, a quarter of the approved patches' late segments falling
    slower than 6 dB a second (the rides', crashes' and open hi-hat's). The fall is carried on at
    20 dB a second at most: the closed hi-hat brush's soft highs, falling 125 dB a second as they
    sank, were carried 40 dB under the hiss within tenths of a second ("the decay is a bit too
    fast"), where its approved patch holds them 15-20 dB under it, falling about 10 dB a second.
  - Where the drum stands clear of the hiss, the model follows it, flat or not: the sizzle crash
    brush's soft 1.4-4.5 kHz holds 2.5-13 dB over the hiss to 5 s, falling 1.5 dB a second, its
    rivets, and the approved patch keeps it.
  - **The end holds only the dither; the recording's noise is read where the drum sounds** (the
    owner, 2026-10-23: "Your low solves are still suffering from recording noise"). The takes fade
    out over their last two fifths or so (the Tom 18 mallet's 2.1 s from about 1.2 s, the sizzle
    crash brush's 6.8 s from about 4 s), and the recording's noise fades under the dither with them:
    the Tom 18 mallet's soft take holds still at -110 to -113 dBFS at 300 Hz-1.1 kHz from 0.4 s,
    where its end read -135 to -141. The model copied that plateau as drum: flat at 500 Hz-2 kHz for
    a second, 4-7 dB over the take's noise as the page plays it, and the sizzle crash brush's soft
    1-4 kHz flat at its noise to 2.4 s. Each band's noise is now read where it first holds still
    after the strike (0.6 s within twice its frames' own noise, and 3 dB a second at most;
    `recording_noise`, `drum_cells.recording_noise`), and stands for the hiss where more. A still
    stretch is noise only under -95 dBFS: the 16-bit takes' noise stands at -96 to -118 in every
    third octave where it shows (the Tom 18 mallet, the sizzle crash brush, the snare edge, the
    15-inch tom rim click), and the slow rings that also hold still stand over it (the sizzle ride's
    -45 to -88, the crash's hard -52 to -78); a gap over the end reading could not part them (the
    crash's soft noise 21-28 dB over its end, the ride's top-band wash 21-33). A drum's noise is the
    quietest of its strengths', one chain recording them all: the Tom 18 mallet's hard hit holds
    still at -94 to -102 at 450 Hz-3.6 kHz, 8-19 dB over its soft's, the kit ringing on. Solved so,
    the Tom 18 mallet's soft 500 Hz-2 kHz falls from -100 to -120 under the take's noise, the crash's
    soft 1-4 kHz to -107 to -119; `drum_screen.py` passes every hit it passed before but the Tom 18
    mallet's soft (13 % off to 17 %): its 40-320 Hz stand over 10 dB over the take in the first 0.4
    s, where the page lifts it 6.6 dB over the level it was solved at (below).
- **The page hears the body's level, the solve its cells'.** Compared at the loudest cells' level
  and left free within each cell's tolerance (up to 12 dB where two takes differ), a solve can end
  with its body loudness several dB off that level, and the page, the gate and `drum_screen.py`
  match the body: the sizzle crash brush's middle hit was compared 3.8 dB down and matched 2.7 dB
  up, its early cells short within their tolerance, and on the page every band of its ring stood
  6-10 dB over the take (the screen: "too loud by 11 dB over 0-2095 ms, 143-2874 Hz"); the Tom 18
  mallet's hard hit 2.8 dB the other way. Holding the body's loudness to the compared level (a
  penalty on the difference beyond 1 dB) brought the crash's middle to 0 % off and its soft and the
  Tom 18 mallet's soft down, but the solve met it with whichever part was cheapest: the snare edge's
  middle raised its 250 Hz strike 8 dB over the take, and matched on the page, everything else sank
  4-8 dB under (12 % off to 25 %). Not in the solve; the level a solve ends at against the page's
  is still open (up to 6 dB on the crash's middle, the snare edge's middle and the Tom 18 mallet's
  soft, which pass the screen all the same since the two rules below).
- **A cell is right anywhere between its two takes; bleed only adds** (the owner, 2026-10-23:
  "rtom18mallet.hard.noise is clearly most off", the listener's screen 40 % off; "all of the tom
  are somewhat off"). A cell's tolerance was the two takes' difference either way around the first,
  capped at 12 dB. The Tom 18 mallet's first hard take holds 22-56 Hz at -77 to -86 dBFS from 0.6
  to 1.6 s, another drum's rumble; its second falls to -100 to -115. Held to the first, the solve
  raised the low band's 1.5 s point toward the rumble, the 60.5 Hz line on that band rang 18-23 dB
  over both takes after 0.64 s, and it cut the line 17 dB for it (back, the 56-71 Hz cells cost 249
  more): the body 5-7 dB short at 160-640 ms, its fundamental falling from 20 ms where the take's
  holds -9 to -11 dB for 100 ms. Now a cell may stand from the quieter take to the louder, each
  `CELL_TOL_DB` and its pitch slack beyond, uncapped; and where the second take is down to the hiss
  (the second hard take's 22-45 Hz late, at its noise), only the model's excess counts. Solved so,
  the line stays (-2.7 dB) and the low band comes down after it instead (-16.6 dB at 0.5 s, -12.1 at
  1.5 s), as the approved patch has it (-6 and -22); the crash's middle passed the screen (27 % off
  to 12) and the Tom 18 mallet's soft (18 to 14), nothing worse.
- **The tick is judged in the strike's first 5 ms, octave by octave.** The tick is a spike 0.07 ms
  wide, inside `ONSET_S`, which the cells leave out; judged by the cells after it, where only its
  filters' ringing reaches, it rose to its +6 dB cap on the Tom 18 mallet's hard hit: its first 5 ms
  stood 22 dB over the take at 2.5-5 kHz and 35 at 5-10 kHz (the old build's 12 and 26; the approved
  patch cut the tick 11 dB, to 2 and 14 over). Now each octave from 300 Hz of the first 5 ms, the
  tick at its lever and every other part as built, is held to the take's within the takes'
  difference; only the tick's lever answers it, so the body table's own onset click cannot pull
  the body down again. Read over the whole band at once it stood 4 dB over, its short mids hiding the
  click. The solve cut the Tom 18 mallet's hard tick 18.9 dB (36 % off to 7, passing), the closed
  hi-hat brush's three 5-9 dB (10 % off to 7 at its soft), the crash's middle 7.6.
- **Held out, the solve did as well** (the owner, 2026-10-23: "perhaps you have overfitted the solver
  for them? Perhaps add more drums to test?"). Its rules set on six drums, frozen, it solved six it
  was never tuned on (the snare brush, Tom 22 brush, open hi-hat brush, ride brush, foot splash, crash
  mallet): 17 of their 18 hits passed `drum_screen.py`, as 17 of the six's 18 did; their page builds
  failed 4 (68 % off at the worst), and the solve stood closer than the approved patch on 11. The
  one failing, the snare brush's middle (15 %), held its 1.4-7 kHz 13-25 dB short from 0.6 s, its
  build's band points at -200 at 1.5 s where its take still sounds; built without the meet (below),
  3 %. A second set of eight after (the Tom 15 mallet, Tom 18 brush, Tom 22 mallet, snare mallet,
  ride mallet, crash brush, sizzle crash mallet, foot chick; without the meet, and with the silent
  points brought back, below): 22 of 24 hits passed, mean 4.7 % off (their page builds 6.7 %, the
  approved 3.7 %). The Tom 22 mallet's soft and hard fail (18, 21 %), as its build did: its 28-90 Hz
  fundamental 15-25 dB short from 0.1 to 1.6 s, a decay, which no lever moves.
- **Silent points where the take still sounds: still open.** Brought back at the take's own fall
  past the point before (where the take stands 6 dB over its hiss and noise), each with its lever,
  they helped the snare brush (hard 5 to 1 % off), the hi-hats and the ride brush, and hurt the
  snare edge's middle (5 to 14 %, its 45-90 Hz loud over 50-90 ms) and the Tom 15 rim click's soft
  (2 to 4 %); on the twelve, 2.8 % off on average either way. Not in.
- **The build sets no levels when the solve follows** (the owner, 2026-10-23: "should it not be the
  default. Seems better, and faster"). The meet set each layer's levels against its take in its own
  renders, by trial; the solve sets them all on the parts at once. Built with the meet and without
  it, the lines reused, both solved, on the twelve drums: 1 of 36 hits failing the screen with it,
  mean 3.8 % off, 101-164 s a drum; none without it, 2.8 %, 44-121 s. The meet had thrown the Tom 18
  mallet's middle: a table line it raised (285 Hz, 71 dB over the hard's balance) stood the body
  34 dB off its take before the solve began, and solved from there its 127-640 Hz stayed 10-14 dB
  short over the first 50 ms (31 % off, the approved patch 22 %); from the levels as read, 4 %.
  Worse without it: the Tom 18 mallet's soft (6 to 11 %) and hard (7 to 12 %), still passing.
  `drum_gate.py` on the same builds fails 19 of the 36 hits without the meet and 23 with it: on both,
  what the solve has no check for, the strike's highs (clicks, or dull with the meet), the rest
  pitch (9 and 8 hits, 6 on both, the same hit often read at a different wrong pitch on each) and
  the soft tails over the recording's hiss. A fresh build's time is mostly the reading of its lines (22 s to 10 min a drum on 2026-10-16), the
  meet 20-75 s of it.
- **A ring never rises late.** From its point at 0.5 s on, a band's curve may not rise. A cell's
  mean cannot see a curve's shape inside it: lowered at 0.5 s and kept at 1.5 s, the Tom 18
  mallet's soft hit swelled 6 dB at 1.5-2.3 kHz solved, and 13-15 dB at 0.6-1.5 kHz in the approved
  patch, which the owner then heard too ("now i can actually hear tha rtom18mallet.soft.appr has it
  too. So I should probably be unaproved"). Of the approved patches, 31 hold such swells, most small;
  over 6 dB: the Tom 18 mallet's soft (two), the sizzle crash brush's soft and middle (four, its 8-12
  kHz 24 dB), the snare brush's (four), the crash's (three), and eight more in six others.
- **The Tom 18 mallet's soft strike is short of its thump.** Its take's strike is a 31-62 Hz thump,
  -30 dB over its first 40 ms against -52 by 100-300 ms; the build's soft reading is 16 dB under it
  there and 4 under in the ring. The build met its loudness with a 250 Hz table line 26 dB over the
  take, which the solve cuts, so the solved hit's body loudness is 7 dB under its take's: matched
  on the page, its ring and its 1-3 kHz stand 7 dB over the take's. The thump is the body table's
  fast first stage, a shape the solve has no lever for yet.
- **The softer strengths' loudness is the build's.** Held, the solve keeps each layer as loud as the
  build left it. Met, eight of the twelve drums' softer layers started 10-34 dB off their takes'
  body (the Tom 18 mallet's middle 34, the hi-hat brush's soft 22, the sizzle crash brush's middle
  19, the snare brush's middle 19, the foot splash's middle 16); as read, all but the sizzle ride
  mallet's middle (13) and the snare edge's soft (9) start within 9 dB.
- **The misses are no verdict.** The approved versions miss by as much as the old builds (the
  18-inch tom mallet's 23.7, 24.0, 20.3 against 20.4, 31.4, 18.4): the owner hears particular
  faults, which `drum_notes.tsv`'s checks read. Of 32 checks, 14 fail the version he noted and pass
  the one he approved; the foot splash's double hit and the ride mallet's ping fail the approved one
  too, and the rest are windows still to be set right.
- **The gate's new checks, calibrated on 51 approved layers.** The sustain read as quarter-second
  medians failed 21 of them (toms, brushes, the ride mallet, their quiet tails a little short);
  weighed by energy it fails none, and the snare brush flutter (-32 dB) and release (-10 dB) still.
  The low half cycles, the polarity (10 of 51 approved layers read upside down, inaudibly), the late
  texture and the octaves under 50 Hz separated nothing and are not in the gate. The Ride 22 brush's
  approved model rings 4-11 dB over its take's last level, which the gate reads as hiss: its takes
  shimmer on, and it went up with an override.
- **The rest pitch is read on its lines** (the owner, 2026-10-24: "yes"). The listener's rest is the
  lowest ESPRIT mode within 12 dB of the strongest over 160-400 ms, and a few dB on one line moves
  it: the concert tom sidestick's soft read 51, 76, 387, 239 and 233 Hz over ten versions while its
  take's 153 Hz line stood within 5 dB of the take's in each, and half of the twelve resolver builds'
  rest failures came back at another wrong pitch on a second build whose levels were close. Of the
  815 gated hits on disk on 2026-10-24 (the hand sites and the resolver's meet, nomeet, sz and s49
  gates), the listener failed 89 on the rest, 82 renders; read on the lines, 27 of them fail at 6
  dB (33 at 4, 17 at 8, 12 at 10). Among them the shell click (724 Hz read 1050: its take's line
  9 dB under, its own 15 over), the percussion stage builds (13-36 dB under) and the resolver's sz
  Tom 15 mallet (9.5 under, 8.9 over). Of the 11 approved hits the listener failed, the lines pass
  nine. The Tom 22 brush's middle (its line at 43.5 Hz against the take's 46: 9 dB under) and the
  sizzle ride brush's soft (the take's strongest line, 323 Hz, missing: 22 dB under) still fail, as
  they do on the page now: they are looked at again, the threshold is not set to pass them.
  Re-gated with their days' fits (job 509a): the concert tom sidestick's v10 passes every strength,
  its soft flagged (the take's 153 Hz line level with the take's in it, its 233 Hz 11 dB under the
  take's there); the rimshot's v13 soft, which went up over "rings at 304 Hz where the take rests at
  1019 Hz", passes (the take's 1019 Hz line 8 dB over the take's in it). The Tom 22 brush's v1,
  heard on 2026-10-19 as "far off, and model too high pitched", still fails its middle (9 dB under);
  its hard, which went up over "rings at 72 Hz where the take rests at 44 Hz", now passes, its 44 Hz
  line 2 dB under the take's and its 72 Hz 3 dB under, and the screen passes it (7.6 % off). The
  listener's reading held it by chance: the pitch the owner heard is its strike's 539 Hz
  (`drum_notes.tsv` `t22brush-539`, `t22brush-hard-mid`), which only `drum_cells.py notes` reads.
- **The hiss windows read the same noise at the same level** (the owner, 2026-10-24: "yes"; found by
  newdawn-9a77). `hiss_bands` read a Hann window's mean bin power, which grows with the window: on
  white noise its 200 ms windows read 4.2 dB under the 0.5 s floor, 0.3 dB once divided by the
  window's sum of squares, as the solve's `hann_power` already reads. A take was "down" while still
  about 7 dB over its floor, and half a second on a model had to stand 6 dB under the floor's power:
  one ringing with its take had to fall about 13 dB in that half second. Of the 668 distinct gated
  renders on disk, 113 failed the hiss as read before and 97 after: 17 pass, mostly cymbals and
  hi-hats ringing down with their takes (the hi-hat return -7 to -27 dB, the hi-hat splash -8 to
  -31, the resolver's crash brush -7 to -9 to -11 to -14; on the page the China mallet's soft, the
  sizzle crash bell's and bow's middles), and one fails (a sizzle crash mallet soft test build,
  -10.8 to -7.9). The sizzle crash brush's approved soft, heard on 2026-10-22 as "the moise has
  seepd into the model", fails either way, +0.6 before and +4.0 after.
- **The take's hiss floor is read at its own end** (the owner, 2026-10-24: "yes"; found by this
  session and newdawn-9a77 at once). `hiss_bands` read both files to the shorter one's end, and the
  long cymbals' models render 10 s where their takes run 17-21 s: the sizzle ride mallet's soft
  take at 9.5-10 s still rang 20-23 dB over its own file end (2-4 kHz -75 against -101, 4-8 kHz -72
  against -95, 8-16 kHz -67 against -90, normalized levels), falling under the 1.3 dB/s the flat test
  allows, so its models were held 10 dB under its ring and failed in every build and on the page
  (+4 to +9 dB). Read to the take's end, of the 176 distinct gated renders whose model is shorter
  than its take (rides, crashes, the hi-hat splash), 71 fail before and 25 after: the sizzle ride
  mallet's take comes down only after the model ends, so it is not read; the crash mallet's sz build
  reads -25 dB where it read -7. No drum the owner heard hiss on is among them.
