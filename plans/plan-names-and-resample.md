# plan-names-and-resample — the drum machine's slot names and Resample, in model drums

**Revision 3 (2026-10-26).** The owner: "Model drums is lacking features from the drum machine. Like
the ability to name the drums. ALso the drums should be prenamed in the presets. ALso It does not
have the resample feature to make sample packs. Make these and do a code review with /agent-loop".

| Rev | Change |
|---|---|
| 1 | The plan: the drum machine's two features ported, its contracts kept (`mxm-drum-machine`'s `plugins/mxm-drum-machine/AGENTS.md`, *Slot names* and *Resample and the sample pack*), adapted where model drums' engine differs (§3). |
| 2 | **Built**: names, the host's note names and Resample, with their tests (the plugin's `AGENTS.md` and `NOTES.md`, the DSP's `capture`). Measured: Init captured in 0.95 s from the built library, 17.5 MB; frozen 2.0 % of a core against 18.1 % live for all sixteen struck every half second. Then the code review (`/agent-loop`). |
| 3 | **Reviewed** (`/agent-loop`, Pi, three rounds to READY): Export writes the kit heard; a same-rate reactivation captures a changed patch; a frozen ringing drum rings as many hits as live; two exports at once write two packs; an audition survives a zero-frame callback and a reset drops it (the last two in the drum machine too). The plugin's `NOTES.md`, *Resample*. |

## 1. What the owner gets

- **Every slot is called something** in every kit and in Init: a name made up from its model's
  kind and how many slots before it play that kind (`bd1`, `sn1`, `tm1`, `ch1`, …), the drum
  machine's codes, so a host's drum lanes read the same across the two instruments. This is what
  makes the drum machine's kits read as named; its kits carry no text, and model drums' won't either.
- **A name can be typed over it** in the slot row's name box (double-click or OPEN, Enter keeps,
  Escape cancels). Typed names are the song's: saved with the plugin's state, never in a kit; a kit
  load or Init empties them.
- **The host is told each Kit slot's name on its key** (the nice-plug fork's note names), which the
  plugin conventions ask of every drum instrument and model drums did not yet do.
- **Resample** (an app-bar toggle) freezes each slot into a one-shot and plays the one-shots instead
  of the models; **Export samples** writes them as a 24-bit WAV sample pack with a manifest.

## 2. Names, as the drum machine's

- Kinds: a model's drum word after "Big Red" (or its synthesized model's): Kick `bd`; Snare `sn`
  (rimshot, edge, brush and mallet too); a sidestick or any rim click `rs`; Tom `tm`; a hi-hat
  closed, closed brush or foot chick `ch`, every other hi-hat `oh`; Crash `cr`; Ride `rd`; China
  and Stack `cy`. Held per model in `params::AVAILABLE_MODELS`, with a test of the rule.
- `src/slot_names.rs` as the drum machine's: the persistent field `slot-names`, `filter_state`,
  `patch_replaced`, the dirty-only GUI transaction (`announce`), `HostNames`.
- The editor's slot row: the name box in place of the number, a cursor stop (`SLOT_NAME_KEYS`).

## 3. Resample, adapted

The drum machine's design, kept: an instance setting `resample`, off in Init and every kit; the
capture at activation, or on the plugin's own capture thread when toggled while running (never
nice-plug's background executor); one capture per engage; a pointer swap on the audio thread; a
failed capture leaves the instrument live; the pack written off the audio thread through
`mxm-audio-file`, never overwriting an existing pack.

Where model drums differs:

- **Its voices are independent** (no shared buses), so a capture renders each slot's model alone
  through the engine, struck at `CAPTURE_VELOCITY`, the mix neutralised, to its park or the cap.
- **A model whose hits ring on** (`Model::rings_on`) keeps ringing under a new hit frozen too: a
  slot's readers ring on, as the drum machine's do (`READERS_PER_SLOT`).
- **The chokes**: a choke group's cut fades a frozen slot over the de-click, as a cut ring does live;
  a hi-hat's pedal close (`Model::close`) and the china's grab are the live models' and are not
  replayed frozen (a named loss).
- **Velocity scales the one-shot's level** (the drum machine's named loss): a frozen hit loses the
  model's strength-dependent tone.
- Tune and Decay stay live as playback controls (Controls 1 and 2): Tune a playback rate, Decay
  shortening the captured tail.

## 4. Verification

The drum machine's tests, ported: names (Init's names, typed names, kit load and Init emptying, the
canonical field, the host's names through the wrapper); captures (a pure function of patch and rate,
truncation reported, non-finite refused, cancellation); the frozen engine (a struck slot plays its
capture, chokes, Level/Pan/Mute after the capture); the bank's handover allocating nothing; the
pack (24-bit files, the manifest, never overwriting, the mix unable to change a byte). Then
`python ws.py check`, the bundle, and the owner's ear.
