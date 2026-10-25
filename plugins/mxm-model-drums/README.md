# mxm-model-drums

A sixteen-slot drum instrument of realistic synthesized drums that reach far past the real ones. In
`Kit` mode MIDI notes 36 through 51 address one retriggerable slot each; a slot can instead claim
MIDI channel 1…16 and play chromatically around note 60. Each slot chooses a model from an
append-only catalogue. The first is the **Ringing kick**: an open kick with a long, low ring and a
second skin under the beater, built from three waveforms of set overtones, a ringing noise and a
click, and tuned by listening against a real drum.

Every control's zero is the real drum. The ranges go far past it — times from an eighth to eight
times, levels from off to well above, two octaves of tuning, a pitch drop from none to far past any
skin — for sounds no drum makes. Velocity moves the sound as a softer stroke does (lower, darker,
less beater); the Velocity control scales how far.

The Ringing kick's controls, as the panel names them: Tune, Decay, Tone, Attack, Velocity, Pitch
drop, Pitch decay, Body, Body decay, Skin, Skin decay, Ring, Ring decay, Click, Noise, Noise decay.
A host sees the same controls as `Slot N Control 1`…`20`: the first seven mean the same in every
model, so automation keeps its sense when a slot changes model. Knobs read in the model's own units
(semitones, decibels, times the reference); typed values and the host use the control's percentage.

Each slot has four modulation routes, shown as rows under the knob they move. A knob's
`modulate` menu takes a free route; a row's cross removes it and keeps its depth. Sources: three
kit-wide LFOs (each with a Sync button), Wheel, Pressure, Velocity and a Random draw per hit. A
slot's sound is set when it is struck; Level and Pan follow their routes continuously.

A new hit restarts the slot's drum while the ring it cuts fades over 5 ms. Slots sharing a choke
group cut each other the same way. Each slot plays on main `L+R` or one of sixteen mono outputs,
`Slot 01`…`Slot 16`; the full CLAP layout exposes all seventeen ports and a stereo-only layout folds
every slot to main. The Output card's **All slots** row sends every slot to its own output, or back
to `L+R`, in one click.

Init plays the recorded kit, a drum on each of General MIDI's drum notes; fifty factory kits follow
it, every one on the same map, from studio kits and brushes to sounds no drum makes.

```bash
cargo xtask bundle mxm-model-drums --release
clap-validator validate target/bundled/mxm-model-drums.clap
```

Licence: GPL-3.0-or-later — see the repository's [`LICENSE`](../../LICENSE).
