# plan-synth-snare — the snare by TWF, built by a tool

**Revision 14 (2026-10-09).** The second model for `mxm-model-drums`: a snare by Targeted Wavetable
Filtering (TWF), the owner's name for the Ringing kick's method ([`docs/drum-synthesis.md`](../docs/drum-synthesis.md)),
taken by the route in [`docs/adding-a-drum-model.md`](../docs/adding-a-drum-model.md). It replaces the
2026-09-30 draft (the archived monorepo's `plans/plan-mxm-model-drums-synth-snare.md`), which was
never committed there.

| Rev | Change |
|---|---|
| 1 | The owner: "lets get started with the snare drum on the model drums. Using TWF for that too", and asked whether a sound could be "automated so you analyse a sound and then generate the waveforms, the filters the envelopes, the noise etc. automatically. ANd then finetune it too". The kick's hand steps become steps of a tool, proved on the kick first. The first reading of the snare (§2). |
| 2 | The owner: "yes" (build the grouping step and the general fitter, the kick first). **Built:** the synth fit's `build` (`examples/twf_build/mod.rs`; steps 1–5 of §3, no hand step), `judge`, and `shipped`, which writes the Ringing kick's reference as a patch (−240 dB from the function: exact). `analyse` shares its line reading and filter fit and reads a byte-identical patch. **The ruler** (established differences soft, middle, hard; Virtuosity's kick layers 1, 3, 4): the shipped kick 52, 53, 38, as its plan recorded. **First build** (one envelope per table, lines weighted by level in dB): 84 on the hard layer before fine-tuning (one table 94, two 89); the halves swapped showed where — the built tables under the shipped filter 84, 76, 73, the shipped tables under the built filter 51, 55, 46: the tables, not the filter. After the step method on the hard layer and the softest strike's controls on the others: 62, 56, 53. **Second build** (each table's two-stage envelope fitted to its lines' summed power, lines weighted by energy, the corner never below the strongest line): 66 before fine-tuning, then **62, 58, 44**: the hard layer within 6 of the hand-tuned kick, 164 in all against its 143, no hand step. **The snare, wires off** (layers 2, 7, 11; one take each): its neighbouring layers read 8 and 30, 20 and 29, 21 and 10 against each layer — the yardstick. Built: one table read best before fine-tuning (65; two 74, three 71), then **60, 55, 54**, mostly tone (26) and pitch (11): one table holds eight of the snare's twenty lines, so the count was chosen before the fine-tuning could use the rest. Next: choose the table count after a short fine-tuning; whether a snare needs more than eight overtones a table; the snare's contact. Each `build` takes about 25 minutes on the kick's three layers. |
| 3 | The owner: "commit this and contimue", and a thought to keep (§6, *Family starting points*). **The table count is chosen after one short pass** of the step method over the settings that shape the whole (`coarse_settings`): the snare's one table, best as read (65 against three tables' 71), was best because the long ring had nowhere to go — after the short pass three tables won (66, loss 343 against 369), and the kick's three won by more (52 against 65 and 76); kick 57, 56, 42, snare 58, 48, 55. **The filter is fitted to what the lines leave, not the tables**: fitted to what the tables leave, it took up where a table's shared envelope missed a line, and a broad band falling over 0.45 s covered the snare's 400–800 Hz lines (32 % tonal from 20 ms, the take 87 %). Snare 41, 46, 47; kick 71, 56, 43 — its soft layer stopped by the two passes of the softest strike's controls while still gaining. **Six passes for the softest strike** (fourteen settings, cheap): **kick 61, 55, 43; snare 37, 41, 47** (yardstick 8–30, 20–29, 10–21). Still open on the snare's hard layer: the strike (it peaks at 2 ms, the take at 4.3), the low band at the strike 6–10 dB loud, the tone at 10–60 ms. Then the wires (§4): from `research:physical-modelling/snare-wires.md`, the buzz begins when the wires first return (7–12 ms simulated), turns random within about 14 ms, is brighter than the attack (centroid about 1.2 kHz, then 3 kHz), and drains the heads (the fundamental keeps 0.34–0.38 of its peak at 80 ms with the wires, 0.77 without). |
| 4 | **A run moves by up to ten a layer from a small change at its start**: the step method is a chain of single steps, so it lands elsewhere; a change is judged across every layer of every drum, never one try. **Tried and taken out:** a table's corner kept above its strong lines (within 6 dB of the strongest) — the hand try opening the snare's long-ring corner read 45 against 47, but built with the rule the wires-off snare read 47, 52, 61 against 37, 41, 47; the patch's level 1 lifted over loud noise (the contact's levels top out at 0 dB) — it never triggered, the noise stands under the lines on both snares (the contact's round 0, −5, −10 dB levels are the step method's first steps, 10 dB on its axis). **The snare with its wires, first build** (Virtuosity's layers 5, 19, 33 of 36; its neighbouring layers read 37 and 46, 68 and 65, 34 and 21 against them — the wires make every hit unlike the next): **62, 67, 57**, the middle layer inside its yardstick. The listener: the soft hit is the hard hit quieter (the softest strike's controls gained nothing); the takes are brighter from 20 to 80 ms (centroid 1.8–2.9 kHz, the model 1.3), 7–15 dB louder at 6.4–12.8 kHz from 10 to 55 ms, and hold their level from 30 to 100 ms — the buzz. **The filter's course measured** (`--course measured`: the broad band's rise from when the remainder's total peaks, its fall after it, its tilt from how its spectrum's centre moves): **the kick 51, 52, 43 — 146 in all against the hand-tuned kick's 143**, better on the soft and middle layers; the wires-off snare 46, 44, 40 (fixed: 37, 41, 47); the wires-on snare 71, 72, 59 (fixed: 62, 67, 57) — its remainder darkens: the snare brightens because its lines die under the buzz, not because the buzz brightens. Judged after a short pass, both starts chose the fixed course on every drum, so the short pass does not predict the end here, and the default stays fixed. **Next: the wires as the voice's own** (§4): a noise that starts when the wires return and follows the heads, new noise on every hit, and the softer hits' own controls for it. |
| 5 | The owner: "Are you sure it is the wires? not internal noise from the drum skin? That the wires cause? But other than that go ahead. An way to cheat that gets the result and does not use too much CPU is great." **Both:** the wires slap the snare-side head and the head radiates the slaps (`research:physical-modelling/snare-wires.md` §2.3, §2.8). **Measured** (Virtuosity's wired layers 5, 19, 33 against the wires-off 2, 7, 11, matched at the strike): 20–39 dB more above 4 kHz; it begins 10 ms after the soft strike, 12 ms after the middle and 13–15 ms after the hard one, peaks at 15–30 ms, falls twice as fast after the soft strike (20 dB in 60 ms against 11) and stands 6 dB higher against it; the 4–12 kHz level folded over the head's cycle varies 1.4–2.3 dB with the wires and 2.3–3.0 without, so it does not pulse with the heads; the head's lowest mode is 20 dB lower by 45 ms. **Built** (§4): the wires as a law in the animated filter's bands, their own controls at the softest strike, and `fresh_noise`; the Ringing kick's renders byte-identical (layers 1 and 4); one voice 1.00 % of a core, 1.08 % with wires. **The build** finds them where what the lines leave dips after the strike and rises again 6 dB or more (not on the kick or the wires-off snare, whose patches as read are byte-identical). Fitted with the rest of the law, the broad band was reshaped around them (11 dB louder, darkening within 67 ms, the 1 kHz octave 4–9 dB short): 65, 71, 59; its softest-strike controls landed where measured (+6 dB, falls ×0.71, returns ×0.57). Fitted after the law, their course held at the dip and the rise (back at 15 ms, 3 ms rise, 0.3 s; height near 4.5 kHz, darkening 3.6 dB an octave): 58 after the short pass against 64 without; **built 61, 71, 52** against 62, 67, 57 without — the hard layer 5 closer, the middle 4 further. On the built patch the wires switched off read 50 and 69 on those layers: by the count the band does not yet earn its place, though without it the model is 8–13 dB short at 4–8 kHz from 12 to 120 ms; the listener reads the model's buzz share over 30–150 ms 2.4 against the take's 0.6. The middle layer's own gap is the morph: its 80–200 ms centroid 1.4 kHz against the take's 0.74, with or without wires. A build takes 18–28 minutes, nearly all of it the listener, one setting at a time. **Next:** what the buzz share reads in the model's band; the middle layer's late brightness; the step method probing every setting at once. |
| 6 | The owner: "last time we found that a more directed approach works better than a linear search. Did you not write that down?" (mxm-drum-machine's `docs/drum-model-fitting.md` §7: one layer, one part at a time), then "yes" to the build working that way, and: "when you have found a good result, then think backwards and try to find out what would have been the fastest way to get those result … What minimum meassurements can get the same result as fast as possible." **The build part by part** (§5's order — onset, pitch, decay, balance — each stage's own settings judged on the listener's parts it makes), summed over the three layers against the whole-sound step method's 184 (wired snare), 125 (wires off) and 146 (kick): judged on its own parts alone, a stage mended them and spoiled the rest through the level match (the wired snare's decay 8 to 0, the whole 56 to 64, its balance to 72); the rest weighed at 0.3, 197, 146 and 160; that and a stage taken back when the whole was further, **176, 146 and 161** (the wired snare 61, 62, 53, its middle layer inside its yardstick). Worse on two drums of three, and taken out: the guide's part-by-part method is a hand's, read with judgement, and the stage that helped everywhere was the onset (the hard layers 58 to 53, 59 to 51, 55 to 48). **Backwards from the best builds** (each group of moved settings put back to the patch as read, established differences soft, middle, hard): the kick (built 51, 52, 43; as read 74, 71, 56) — its softest strike's thirteen controls 73, 71 (2.1 semitones lower, the tables' mix ±2 dB, the noise −2 dB: what the soft layers' own reading gives), its overtone levels 54 on the hard layer (moved ±4 dB), its broad band 56, 60, 51 (5 dB under its first try and shorter: the first try's 6 dB over the remainder's mean is wrong), its contact's 19 settings nothing; the wired snare (built 61, 71, 52; as read 62, 75, 69) — the search gained 17 on the hard layer and 1–4 on the others; the tables' levels and rises 68 on the soft layer, the rings 66 and 57, the overtones' phases 76 on the middle; its wires as tuned worse than as measured (put back, 61, 67, 50). **So the fastest route reads more and searches less**: every layer read as the hardest is and the softest strike's controls set from the differences; the broad band's first try at the remainder's level; the line levels read again where the overtones moved; no search over the contact; then a short search over the settings that moved. |
| 7 | The owner: "try that". **The softer layers read, not searched** (on each drum's patch after the hard layer's step method; soft, middle; neutral controls and the searched ones beside): the hardest's lines fitted again to each softer take from the listener's rest pitch (the soft kick +0.05 semitones from the hard, the snares −0.33 to +0.19) and what they leave read as the filter's first try reads it; each control the least-squares fit through zero of the layers' readings against their shares — the kick 69, 64 (neutral 73, 71; searched 51, 52), the wired snare 79, 83 (neutral and searched 61, 71), the wires-off snare 50, 47 (neutral 59, 53; searched 41, 46). One read control at a time in the searched patch, none beat the search's value but the wired snare's wires (level 57, 69; fall 59, 69); the worst were the kick's tune (read the hard layer's pitch, the search 2.1 semitones lower: 66, 59), the tone read from the noise's slope alone where it also moves the tables' corners (65, 54; the wired snare 71, 76), and the tables' mix read from their lines at the strike (the wires-off snare's third table −16 dB against the search's −3: 50, 47). Fitted to the softer layers' band levels instead (the renders read in the filter's bands at the law's knots, by least squares, so every way a control acts counts; a minute a drum), the bands came 1–1.4 dB closer, the controls ran to their axes' ends, and the counts did not follow: the kick 61, 66, the wired snare 65, 68, the wires-off snare 72, 61. The takes say what the drum does; the search finds what brings the model, with the hard layer's compromises, closest. **Searching less**: the contact held out of the hard layer's search (worth nothing, revision 6) and one pass, the kick 49, 65, 44, the wires-off snare 37, 41, 47, the wired snare 66, 65, 52 — 466 in all against 455; eight settings tried at once and the moves that helped taken together (the hard layers' loss lower on two drums: 240.7 against 254.2, 296.5 against 311.0), 51, 61, 44, then 55, 48, 43, then 55, 71, 56 — 484. Each lands elsewhere by its path; both taken out. **Built: the step method tried ahead** (`steps_ahead`): the settings after the current one tried at once, each as if none before it moves, the first that moves taken and the tries after it thrown away, so the result is the step method's exactly — a try moves its setting about one time in three (26–36 % over four builds). The kick's build (contact held, one pass), alone on the machine: one at a time 1004 s (the tables chosen 251, the hard layer 312, the softer 423), four ahead **546 s** (178, 160, 191), eight ahead 617 s (renders at once run slower each, and most of eight's are thrown away); the same patch byte for byte at one, four and eight. **So the minimum measurement is the listener's own comparison**, sooner: what can be read from the recordings stands in for it on the wires alone. **Next:** the wires' softest-strike controls read from the layers as a start (the step method stops after a pass whose every first step fails, and on the wired snare none of its seventeen moved); the listener's renders at once run slower each, most likely by the cores they land on (the owner: on the hyperthreads' second threads or the efficiency cores; this machine's i9-13900K has 8 performance cores of two threads and 16 efficiency cores, and four ahead render eight at once, eight ahead sixteen). |
| 8 | The owner: "try reading the wires' soft controls as a start". **Built** (`read_softest_wires`, a wired drum's build only): each layer's first take and the voice's render at its velocity read alike — the wires' level at 5 kHz against the body loudness the listener matches renders by, their return and their fall — and what the take changes from the hardest's, less what the render changes, fitted through zero against the layers' shares, before the step method on the softer layers. Read on the wired snare: the soft and middle takes' wires 4.1 and 4.2 dB up on their body, returning ×0.67 (10 ms against 15), falling ×0.88 and ×1.01; the controls as read +5.7 dB, ×0.57, ×0.90, the softer layers 63, 71 against neutral's 61, 71 — the level against the swap of revision 7, where −3 dB read 57, 69. From there the step method moved for four passes (loss 406.1 to 401.2; from neutral it stopped after one, every first step worse): **built 56, 70, 52 against 61, 71, 52**, the hard layer the same patch byte for byte; the wires ended +4.2 dB, falling ×0.71, returning ×0.79. A reading as a start, not as the answer. The kick and the wires-off snare have no wires and build as before. |
| 9 | The owner asked how drums would be made from modules — sines for the overtones, filters for the ringing noise — and "yes" to checking whether a velocity-shaped strike (one filter on the excitation, as a pinged resonator bank has) explains the softer hits. **Measured** (the hardest's lines fitted again to each softer take; each line's level change from the hardest against the change in body loudness, weighted by its energy; weighted rms dB left about one constant, then by one level a table — TWF's mix controls — by a smooth curve in log frequency, and by both, three numbers each but both): the wires-off snare's soft layer 3.8; 2.0, 2.4, 1.6; the wired snare's soft 8.0; 6.1, 7.0, 5.9 and middle 6.5; 4.3, 5.2, 3.3; the kick's soft 5.4; 5.1, 5.3, 4.8 and middle 6.9; 6.3, 6.7, 5.4 (the wires-off middle layer's refit failed, seven lines at the fit's floor). One level a table explains more than a strike's curve on every layer, and the noise's band changes do not follow the lines' curve. Velocity also changes what no filter on the strike can: the soft kick barely glides (the glide's depth ×0.09 on the middle layer), and the wired snare's heads ring 1.7 times longer when struck softly (the wires drain them less; the wires-off snare's T60s ×1.02). So the velocity morph's controls — a level and a decay a table, the glide, the tone — are the drum's own, and a strike filter in their place is not taken. |
| 10 | The owner: "go ahead" (the snare's heads, the wires-off hard layer first), then on the line "3 shared envelopes on 3 waveforms", which these docs gave as theirs: "I did not set that. You did. And you were obvioulsy too specific. There are no rules for how to get it to work. Just that we should not break the patents. Everything that works is fair game. more waveforms, mor filters etc." **What holds the wires-off snare's hard layer back** (47 established on today's code; the kick 51, 52, 43, the wires-off snare 37, 41, 47, the wired snare 56, 70, 52): tone in the first 60 ms (24 of the 47: too bright to 30 ms, too dark from 30 to 60) — its 335, 670, 839 and 1190 Hz lines hold or build 2.5–3.4 dB for 17–49 ms in the take, the snare-side head driven through the shell's air, and read as falling from the strike they start 5–10 dB loud; the third table's lines take a long tail from its faint long lines (335 Hz 20 dB loud at 500 ms) and its low-pass closes to 1.2 times its lead, cutting the 487–628 Hz lines (8 dB short at 180 ms) and bending the lead so the listener loses it from 160 ms; and two pitch readings worth 66–68 units each where most are 1–10 — the take's late 226 Hz beats with a faint 220 Hz line and goes unread, its rest pitch 335 Hz, while the model's 226 Hz rings clean. One change at a time on the tuned patch moves nothing (the step method's balance holds it), so each change is built. **The corner's floor at twice the lead**: the hard layers 40, 40, 55 (kick, wires off, wired), the softer worse on all three, 486 in all against 449: taken out. **A fourth table** (the voice's `TABLES` 4, the fit's settings in a rung 11 of their own, the export writing an off table as `Table::default()`; the Ringing kick's layers 1 and 4 byte-identical, its reference −240 dB from its patch): every drum starts closer in four than in three (after the short pass the kick 44 against 55, the wires-off snare 55 against 59, the wired snare 57 against 58) and chooses four; built, **62, 55, 39; 44, 41, 39; 64, 67, 55** — the hard layers 133 against 142, all 466 against 449, within a build's ±10 a layer. **Grouping by each line's share of the sound** (a group's shared envelope against its lines' lives, each moment weighed by the line's share, the larger of the take's and as played; the lines left out of a table missing all their life), so the faint long lines take tables of their own (the wires-off snare's cost 797 in three tables, 202 in four, the 220 Hz line in): the kick **51, 52, 34**, closer than the hand-tuned kick on every layer (52, 53, 38), but the wires-off snare 46, 49, 46 (335 and 839 Hz now share 226 Hz's envelope and die too fast, 226 Hz rings on) and the wired snare 66, 59, 58 (one table chosen) — 461 in all; not taken. **The ruler's near ties**: late in the wires-off take 839 and 335 Hz stand 0.2 dB apart (−39.1, −39.3); one take a layer gives no spread, so whichever way the model tips, the strongest mode and the rest pitch read as misses of 60–220 units, and a build lands on either side — the larger part of the snares' swing from build to build. The listener's headline already joins readings taken at a rest pitch from another mode into one cause; its count and the fit's loss do not. **Next:** the owner's word on counting such a flip as one cause in the fit's loss; then the snare's lines that hold before they fall. |
| 11 | The owner: "go ahead, we need to get this good" (a mode flip scored as one cause), then "this is taking very long. Are you trying to straight up recreate measured sounds or are you trying to model the instruments" and, on the listening page (the wired snare 49, 75, 50; the wires-off snare 37, 41, 47; the built kick 51, 52, 34; the shipped kick): "these are not 1:1 but i think that they are good enough - except that the softer the bass drum the lower the pitch. That does not follow the recording". **Built:** a flip of the rest pitch or the strongest mode to another mode costs the search's loss one difference (`kick_fit::FLIPS_AS_ONE`, the synth fit's; the physical fit's loss as it was), and `judge` counts each layer both ways — on every drum the near ties are 6–13 of a layer's count (the kick's soft layer 51, 40 once counted); a table's **swell** (`Table::swell`, 0 off: the Ringing kick byte-identical), read from its lead in the listener's first mode window (the wires-off snare's 335 Hz table from 0.68 over 60 ms, the wired snare's 230 Hz table from 0.43; read through a 12 Hz band instead, a line's onset smeared over tens of milliseconds, a render falling from its strike reading 2 dB up); and the **softest strike's tune read** from the layers' rest pitches, out of the search (`read_softest_tune`, a layer whose rest pitch is another mode left out) — the soft kick rests 0.05 semitones from the hard, where the search had put the built kicks 2.1 and the hand-tuned Ringing kick 2.4 down. Rebuilt soft (`soft`): the built kick **57, 45, 34**, the shipped kick 69, 54, 38 (its hand-tuned softer controls had leaned on the drop). Builds one at a time from now on, below normal priority (the owner: "stop running so much in parallel, my machine is unusable"); a build drifts by ±10 a layer from its path, and the comparisons of this revision (flips, swell, four tables, the groupings) lie within it — the listening page decides. **Next:** the owner's ear on the two kicks at the recording's pitch; which kick ships. |
| 12 | The owner, on the listening page: "Kick, the shipped Ringing kick — soft hits at the recording's pitch (new) - is the one that sounds the best. No change in pitch with velocity." **Exported** into `ringing_kick::reference()` from that patch: the hard strike as it was (−1.00 dBFS), the softest strike's controls made again — tune +0.05 semitones (was −2.4), the tables' mix 4.5, −3, 1.5 dB, their decays 1.19, 1.12, 2.51, the glide's depth 0.9 and time 2.0, attack 0.77, click −15 dB, noise −4.5 dB and its decay 0.89, tone 0.55; `reference` shows the function within −120 dB of the patch at every velocity (−240 at the hardest). Its layers 69, 54, 38 against the takes; the snares as built are "good enough" (the owner). |
| 13 | The owner: "yes" (the snare into the plugin). **Built** (§5): `twf_snare.rs`, model 4 — its reference the wired snare build the owner heard (49, 75, 50 established differences), exported with its wires, their softest-strike controls and new noise every strike (`export --fresh-noise yes`); at six figures it read −92 to −96 dB from its patch, the noise's many band levels rounding, so at eight (`--figures 8`), −131 dB at every velocity; trimmed to peak at −1 dBFS (1.2010). Its controls: the common seven, its four tables' levels and decays (Crack, Head, Shell, Ring), Noise and Noise decay, and the snares — level, decay and return; no click, which the build left off. `model.rs` holds the curves both models share; the engine holds two voices of each available model a slot (`MODELS`): the kick through the engine the reference exactly, as before, the snare its own, a model change fading the old ring over the de-click. The panel is each model's own in the same cards, at most three knobs a row, so the smallest window holds (a test). Checks: the fast tests (the plugin's 41, the engine's 13), `clap-validator` 35 passed, 0 failed, 9 skipped, the host tests through MXM Player (5, the snare chosen by the host among them); the engine's cost with both models held: idle 0.4 % of a core, one slot 1.5 %, sixteen 18.8 % (one model: 1.2 % and 18.4 %). **Next:** the owner plays a kit; the model built on demand, as §5 asks, before the catalogue grows. |
| 14 | **A third model by the same route: the Damped kick, model 5** (the owner: "There was another kick that we tried … old worn and dirty"; "big rusti it was"). The build read Big Rusty's damped kick into four tables (46, 49, 26 established differences; the hard hit "very good"). The soft hits, by the owner's ear ("too many overtones … too sharp and attack … a little too long decay"; "can also just be noise spectrum") and measured against all four takes: a softer strike (`vs_attack` 0.12), less noise, the long ring's and the noise's decays not stretched (39 on the soft layer). The middle ("a little too long decay … the recording is more dampened"): the voice's new **middle strike** (`Middle`, off by default, the other models bit-identical), its decays 0.87 of the hard strike's, the soft layer re-solved to render as before. The owner: "good enough". Exported at eight figures, −138 dB or closer at every velocity; trimmed to −1 dBFS (1.3107); on the panel with seventeen controls. Checks: the fast tests, `clap-validator` 35/0/9, the host tests (5); the engine with three models: one slot 1.6 %, sixteen 19.0 %. **Next, in the build:** read the softest strike's attack from the takes' onset, as the tune is read, and turn the middle strike on where a middle layer's early fall is not on the line. |

## Context

The Ringing kick (three tables, the animated filter, a click, a handful of controls, velocity as a
morph) reached 36 established differences against Virtuosity's hard kick, where the takes differ
from each other by 3–12, and plays in the plugin. Half its route was already a tool: `analyse` reads
a take's lines and noise; `tune` steps the settings against the listener; the velocity morph is fitted.
The other half was done by hand: which lines go in which table, each table's settings, the 531
settings of the fit tool, written for a kick.

**Outcome:** a TWF snare, model 4 of the catalogue, tuned against one recorded snare, with its
controls and velocity morph; and a tool that makes a TWF patch from a recorded drum's layers with no
hand step before the fine-tuning, so the next drum costs a run, not a week.

## 1. The reference

**Virtuosity's snare, centre hits, its snare microphone**: the kick's kit, so the two models belong
together. 36 velocity layers with the wires on and 12 with them off, no round robins: the
neighbouring layers are the yardstick, as the listener's neighbour comparison already reads them.
The wires-off layers let the heads be fitted alone before the wires go on. The draft proposed it; it
stands unless the owner picks another (Frankensnare, Big Rusty's 14-inch, Swirly's, VCSL's). The
manifest is local and never committed.

## 2. The first reading (2026-10-08)

`analyse` on the wires-off hardest layer (`snareoff_center_vl12`), unchanged from the kick:

- **The lines fall into three lives, as the kick's did.** The strike's lines die in 40–170 ms (549,
  613, 671 and 757 Hz); the heads' middle in 0.3–0.7 s (226, 331, 839, 1190, 1341 Hz); a long ring
  in 0.9–2.2 s (180, 285, 389, 489 and 891 Hz, the last a beating pair). The kick's three tuned tables
  hold the same three: a strike table (T60 24 ms), the body (0.65 s), a long ring (1.35 s).
- **A snare has no body line.** The listener's rest pitch read 331 Hz while the strongest line is
  226 Hz, 17 dB above it, and 549 Hz is 15 dB above it. `analyse` takes the rest line as the body that
  leads and glides; for a snare no line leads. The glide it read is small: 1.9 % over 0.5 s.
- **The strike's noise law failed.** Fitted after the lines, the contact sat at its 5 ms start in
  every band and one ring went to +50 dB for 3 ms: the stick's contact needs fitting on its own
  terms, before the rings, and is the first thing to fix for a snare.

## 3. The route, as a tool

Each step the kick took by hand becomes a step the tool takes. The kick is the check: run from
nothing on Virtuosity's kick, the tool must come near the hand-tuned Ringing kick (36 established
differences on the hard layer, 52 and 53 on the soft and middle). How far it stays is the measured
cost of the automation, and the owner hears both.

1. **Read** (exists: `analyse`). Generalised: no line is assumed to be a body; each line's glide is
   read on its own.
2. **Group the lines into tables** (new; the step done by hand on the kick). Lines are grouped by
   their life: attack, both decay stages and glide, weighted by level. Within a group, higher lines
   dying faster is the table's moving low-pass, not a reason to split. A table's pitch is its
   strongest line's, the others ratios to it, rounded to the table's step; their phases are the
   analysis's. How many tables: one more while it removes established differences beyond the takes'
   own spread, so a drum gets the tables it needs, not three because the kick had three.
3. **The animated filter** (exists): the contact first, then the broad band and the rings on what
   the tables leave.
4. **Fine-tune** (exists as `tune`, the step method of `drum-model-fitting.md` §7). Its settings are
   made from the patch's structure (its tables, rings and bands), not from a list written for one
   drum. The settings after the current one are tried ahead on the machine's cores, with the
   one-at-a-time result exactly (revision 7).
5. **The softer layers** (exists): the controls at the softest strike, searched on the soft and
   middle layers by the listener, the hardest layer held; read from the recordings instead, they
   lost on every drum (revision 7).

Order of work: steps 1–2 and the generalised fitter, checked on the kick; then the snare's heads on
the wires-off layers; then the wires on the wires-on layers, the heads held; then the softer hits.
The tool's analysis is a diagnosis and a start, never a curve that ships: what ships is a patch of
laws, a few tables under shared envelopes ([`docs/adding-a-drum-model.md`](../docs/adding-a-drum-model.md) §1).

## 4. What a snare adds

Each kept only while the listener shows it earns its place:

- **The wires** (built, revision 5): a broad band of the animated filter's own, silent until the
  wires' first return, then rising, falling in two stages and tilting, with their own controls at the
  softest strike — level, fall and return (`Wires`, `Controls::wires_*`). The buzz is the snare head's
  noise, set off by the wires' slaps; it comes late and does not pulse with the heads' cycle
  (measured, revision 5), so it is a law in the bands, no follower of the tables, and costs nothing a
  sample beyond the bands it keeps sounding. The build finds it in what the lines leave — the high
  band dipping after the strike and rising again — and fits it after the rest of the filter, its
  course held at what the dip and the rise show.
- **New noise on every hit** (built, `fresh_noise`): a snare is mostly noise, and one noise replayed
  sounds like a machine gun. Each strike after a voice's first moves the seed; a render stays
  reproducible.
- **A fourth table** (built, revision 10): every drum's build starts closer in four.

## 5. Into the plugin

By `docs/adding-a-drum-model.md` §8, on the owner's approval of the tuned patch: the patch exported
as the model's reference, a model module beside `ringing_kick.rs`, model 4 in the catalogue, its
names on the panel. The voice (`SynthKick`) is a TWF voice, not a kick's; it is renamed when the snare
lands, the kick's renders bit-identical. **The engine learns to hold a second model, built for a
catalogue of hundreds** (the owner, 2026-09-30: "When/if we get 200 drum/percussion models will the
startup time and memory not suffer when they are all pre calculated on plugin load, instead of on
model load?"):

- a model is built when a slot loads it, off the audio thread, and handed over lock-free; until it
  arrives the slot keeps its old model's ring; a kit load builds only its distinct models;
- slots playing one model share its tables, and a model no slot uses is freed;
- the animated filter's calibration is built once per sample rate and shared by every model;
- a table is as long as its highest overtone needs, measured before it lands.

**Done (revision 13):** the snare is model 4, "Snare" on the panel (`twf_snare.rs`), its reference the
built wired snare exported at eight figures with new noise every strike; what the models share is
`model.rs`; the engine holds two voices of every available model in each slot (`MODELS`), so a
model change allocates nothing, which holds for a handful of models.

**Done (2026-10-16), when Big Rusty's kit made the catalogue nineteen:** a model is built when a
slot asks for it, off the audio thread, and handed over lock-free (`engine::ModelLibrary`,
`Engine::wanting`/`install`/`spare`; the plugin's own builder thread, `rtrb` queues); until it
arrives the slot plays the model it has; slots playing one model share its tables, and a model no
slot plays is let go; activation installs every slot's model at once. **Still to do:** the animated
filter's calibration shared, a table only as long as its highest overtone needs, and the voice's
rename.

## 6. Beyond drums

The owner's further aim: a soft, a medium and a loud recording of one sound, a guitar's say, turned
by the tool into a model of its own; after several, a look at whether one engine holds them all,
which would be `mxm-twf` (`ops/notes/synths.md`, after this product is finished). This plan only keeps
the tool's core free of anything a drum alone needs, so it can be tried on other instruments. What
they will ask of it is in `ops/notes/todo.md`: a held note and its release, stiff strings' stretched
overtones, a keyboard's range of pitch.

**Family starting points** (the owner, 2026-10-08: "Perhaps it will need some pre-tried models for
different sounds? Like drums, percussion, guitar/bass, violins, flutes etc. Ther is probably some
families that can be easier analysed if there is a known starting point"). A family's patch — how
many tables and what each holds, the shapes of their envelopes, the filter's rings and contact — as
the build's start, so a new drum begins from the kick's or the snare's structure rather than from
nothing, and the fine-tuning searches near a known answer. The drums are the first family; each
drum the tool builds is a candidate member. Kept in mind for the tool: what it reads and how it
starts stay separate, so a family's start can replace the read one.

## 7. Related techniques

Partials grouped by shared envelope into one wavetable each is **group additive synthesis**
(Kleczkowski, *Computer Music Journal*, 1989; Eaglestone and Oates, 1990). Choosing a few wavetables
automatically to match a recorded tone is **wavetable matching** (Horner, Beauchamp and Haken,
*Methods for multiple wavetable synthesis of musical instrument tones*, *JAES*, 1993, by genetic
algorithm; surveyed in Horner, *Auto-programmable FM and wavetable synthesizers*, *Contemporary Music
Review*, 2003). Sonic Charge's Synplant 2 (2023) makes a patch of its own synth from a sample. TWF's
own parts beside them: each table's glide, linear in hertz, in two stages; each table's moving
low-pass; the noise as a law of third-octave bands with moving rings and a contact; velocity as a
morph of the controls. Step 2 starts from the group additive literature's grouping methods, read
before it is built.

## 8. What must not break

The Ringing kick's reference renders unchanged (its tests and the fit's `reference` mode); the kick's
fits read the same (`examples/kick_fit/mod.rs`' contract); the plugin's 650 parameters, the model
domain and Init unchanged but for model 4 becoming available. No recording, render or value read from
one is committed; the tuned patch crosses only as the owner-approved reference.

## 9. Decisions

- **The owner:** the reference snare (§1 stands until the owner picks another), the model's name, whether
  the tuned snare ships.
- **Settled by measurement:** the number of tables, which of §4's additions stay, the controls'
  curves.

## Verification

The listener's established differences per layer beside the neighbouring layers' spread; the tool on
the kick beside the hand-tuned kick; the voice's cost; the owner's ear on a listening page; then the
plugin's gates as the kick's.
