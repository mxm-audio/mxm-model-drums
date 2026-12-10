# plan-drum-machine-models — the 808 and 909 cymbals and the 909 bass drum, from their recordings

**Revision 2 (2026-10-25).** The owner: "i want you to add the 808 and 909 cymbals to model drums.
And the 909 bass drum too. We already have the samples they just ned to be made into models. Dont
do the work just add them in the scaffolding so it will be done". Four drum-machine voices become
models by the route Big Rusty's kit took: built from their takes (`--metal yes --solve yes`), gated,
tuned by hand, approved on the owner's page, then exported into the plugin
([`docs/adding-a-drum-model.md`](../docs/adding-a-drum-model.md),
[`docs/modelling-a-cymbal.md`](../docs/modelling-a-cymbal.md),
[`docs/hand-tuning-a-drum.md`](../docs/hand-tuning-a-drum.md)). **Nothing is built yet**: this plan is
the scaffolding, its open decisions in §5. **It waits until after the first release** (the owner,
2026-10-25: "at the moment we are working on finishing the plugins for a first release. So no new
models"); the models are catalogue rows, not parameters, so they break nothing when they come.

**The 909's sound in model drums, not a faithful 909** (the owner, 2026-10-25: "We just want a model
of the 909 that can have many parameters as the other models ... This is not an attempt to recreate
a faithfull 909 drum machine. Just to add the 909 sound to the model drums too. With all the
advantages that that gives"). Each is a kit model like the others: the kit's sixteen controls, its
strikes from soft to hard, its ring. The machine's own quirks are not a goal: its hiss is cut as
any drum's ("His is not an important paramter in this context"). A faithful machine is
mxm-drum-machine's, which plays these voices as circuit and PCM models (its Three-path cymbal,
Six-bit crash and ride, and its 909 bass drum); neither replaces the other.

| Rev | Change |
|---|---|
| 1 | The four drums, their recordings, what sets them apart from Big Rusty's, the steps and the open decisions. |
| 2 | The owner's two rulings: the 909's sound with the kit's controls, not a faithful 909, its hiss cut as any drum's; and the strikes below the hardest derived from how the approved models change with velocity (§2). |

## 1. The drums

Working names: the drum's name in the local manifest and its label on the local review page, not
its panel name (§5.2).

| Drum | Voice | Recordings (`research:sources/analogue-drum-machines/recordings/`) | Takes | State |
|---|---|---|---|---|
| `m808cy`, "808 Cymbal" | TR-808 cymbal (CY) | `rr808-silent5/`: `CY T<tone> D<decay>[ AC]-01…08`, tone 1, 3, 5, 7, 9, 11, decay 1–11. Beside it Fischer's `Roland TR808 hifi set/` (serial 103852, individual outputs, one hit a setting) and Reverb's 808 `Cymbal` | Eight a setting | To build |
| `m909crash`, "909 Crash" | TR-909 crash | `reverb-drum-machines/`: TR-909 pack's `Crash Min/Mid/Max/Full Decay` and `909 Crash Accent Min/Mid/Max Decay`; mxm-drum-machine's six-bit crash is resynthesised from its `Full Decay`. `edgarmaguyon-tr909/`: 43 chops | One a setting (Reverb); Maguyon's four a setting overlap (§3) | To build |
| `m909ride`, "909 Ride" | TR-909 ride | Reverb's `Ride Min/Mid/Max Decay` and `Ride Accent …`; mxm-drum-machine's six-bit ride is from its `Max Decay`. Maguyon: 44 chops | As the crash | To build |
| `m909bd`, "909 Bass Drum" | TR-909 bass drum | Maguyon: 4,536 chops, four hits a setting, swept tune (hours), attack (minutes), decay (seconds) as its RTF tells, and the continuous 3,712 s take. Reverb's `Kick [Accent] Low/Mid/High Tone Min/Mid/Max Attack Min/Mid/Max Decay`. Rob Roy's set in `archive-org-drum-machines-collection/` | Four a setting (Maguyon); one (Reverb) | To build |

What each set is worth, measured, and its terms: that folder's `README.md`. The recordings stay in
the research repository and never cross; what crosses is a patch of laws, as for every drum.

## 2. Velocity: derived from the approved models

The owner (2026-10-25): "I dont believe that 808 and 909 machindes changes timbre based on
velocity. So we must derive the rules for that from the how the other models reacts to velocity and
then oncorporate that as a best guess into th X0X sounds." A machine has only an accent, on or off
(`research:instruments/analogue-drum-machines.md` §3.10, §4.10): two points, no curve to read. So:

- **Each drum is built from one strength**, the hardest; the build already takes a sound recorded
  at one strength from its loudest layer. Which takes, accented or not, is the setting's (§5.1).
- **Its soft and middle strikes are the approved models' rule, applied as a best guess.** A rule is
  read from the approved patches (`target/approved/`, read only) of the stick-struck models of the
  drum's family: how each softer reading differs from its hardest, as relative quantities a patch
  can take in place of its own reading. These are each band's level curve against the hardest's, by
  the band's frequency, the tick's peak, the tables' levels and decays, the strike's velocity, and
  the level between strengths (the hand-tuning guide's "Levels between the strengths"). Take the
  median across the family; their spread is how far a guess may sit from it.
- **The families, proposed:** the crashes (Crash 17, Crash 17 sizzle, China 18, the stack) for the
  808 cymbal and the 909 crash; the rides (Ride 22, Ride 19 sizzle) for the 909 ride; the kicks (Big
  Red Kick 24 open, the Damped kick, the Ringing kick's velocity morph) for the 909 bass drum. Check
  each family's rule hangs together before it is used: a family whose models disagree beyond their
  spread is split, or narrowed.
- **The rule is written into each drum's softer readings** (`Metal::softer`, the patch's `velocity`
  and `middle`) as a version of its own in `target/hand/<drum>/`, its log naming the rule. Not
  `Model::struck_at`, which keeps one tone at every velocity.
- **The gate judges the hardest against its takes; the softer strikes have none.** They are checked
  against the rule (inside the family's spread), and then by the owner's ear.

## 3. What else sets these drums apart

Each is a question for step 1 or 3 (§4), answered with a measurement before the first build:

- **The 909's takes may barely differ.** Its crash and ride are one ROM stream under an analogue
  envelope, and a bass drum repeats itself (RR-808's 808 bass-drum takes peak within 0.1 dB of each
  other); the 808 cymbal's eight do differ, their peaks 1.1 dB apart (the recordings' README). The
  gate and the listener judge a model against the difference between two of the drum's own takes;
  near zero, every check fails. How the gate reads a drum whose takes do not differ is the gate's to
  mend, with its measurement, before any of these goes to the page
  (`crates/mxm-model-drums-dsp/AGENTS.md`, Work Guidance). Reverb's 909 sets also hold one take a
  setting, where the gate wants two.
- **Maguyon's crash and ride overlap.** His hits are 500 ms apart and these tails run past a second,
  so a chop holds the next hit, and the chops carry fade-outs. Its bass drum is clean.
- **The 808 cymbal is six square oscillators** through band-passes and three nonlinear paths (§3.8
  of the research page): inharmonic lines and their odd harmonics, which the metal's bands of
  partials can hold. Read them from the takes.
- **The 909 bass drum is a kick**, a reset VCO's sweep with a pulse and noise attack (§4.3). Big Red
  Kick 24 open (model 6) took the cymbal route; its sweep is the glide (Controls 6 and 7).
- **The hardest's standard is the machine's own recording**, as the original recording is every
  drum's. The acoustic models' rule, that only a kick is measured beside a 909 and only for impact,
  is untouched.

## 4. Steps

The rules for each step are the DSP crate's `AGENTS.md`, Work Guidance; this lists the order.

1. **The takes.** Each drum's setting (§5.1) and takes, written into a local manifest and kit list
   (`target/listening/<date>-drum-machines/manifest.tsv` and `kit.tsv`, never committed; their
   columns are `tools/drum_kit.py`'s doc), the kit list's rows the review page's next free ones.
2. **The velocity rule** (§2): a tool that reads it from the approved patches, family by family,
   and writes it into a patch's softer readings. Tried first on an approved model with its own soft
   and middle takes, which the rule must come near without them.
3. **The gate, on a select set**: the takes that do not differ (§3) and the softer strikes judged
   by the rule (§2), tried on one drum and a control or two before the rest.
4. **Build and gate the hardest, one drum at a time, at low priority**:
   `tools/drum_kit.py <manifest> <kit> --only <drum>`, run as a job in `target/hand/jobs/`. The 808
   cymbal first (eight takes), then the 909 bass drum, then the crash and the ride.
5. **The rule applied** to each drum's soft and middle (§2).
6. **Hand-tune** what the gate passes, each step logged in `target/hand/<drum>/`.
7. **The owner's page**, only through `tools/drum_gate.py` and `tools/drum_screen.py`.
8. **Into the plugin** on the owner's approval: each the fit's `export-spec` into `src/kit/`, the
   kit's control set (the brief's *The kit's controls*), the catalogue's next ID in the order they
   render (the brief's Appendix A), its panel name and its retrigger (§5.2, §5.3).

## 5. Decisions

Open, the owner's:

1. **Each drum's setting**, the controls' zero, and its takes, accented or not: the 808 cymbal's
   tone and decay; the crash's and the ride's decay (mxm-drum-machine took Full and Max); the bass
   drum's tune, attack and decay.
2. **Panel names.** Big Rusty's kit is named for where it came from ("Big Red …", the owner,
   2026-10-21); mxm-drum-machine keeps the machines' names off its labels.
3. **Retrigger.** Big Rusty's models ring on; a machine's voice restarts its envelope on a new hit.
4. **The hats** (808 closed and open, 909 closed and open): not in this plan unless asked.

## Verification

None yet: each step's checks are the DSP crate's (`drum_gate.py`, `drum_screen.py`, the listener),
and a model's are those in `crates/mxm-model-drums-dsp/AGENTS.md` once it lands in `src/kit/`.
