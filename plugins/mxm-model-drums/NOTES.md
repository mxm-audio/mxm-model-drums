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
