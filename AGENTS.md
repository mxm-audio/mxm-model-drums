# AGENTS.md — mxm-model-drums

DOX rail for this repository. Project-wide instructions, durable workflow rules, and the
top-level Child DOX Index.

---

# DOX framework

- DOX is a highly performant AGENTS.md hierarchy installed here
- Agents must follow DOX instructions across any edits

## Core Contract

- AGENTS.md files are binding work contracts for their subtrees
- Work products, source materials, instructions, records, assets, and durable docs must stay
  understandable from the nearest applicable AGENTS.md plus every parent AGENTS.md above it

## Read Before Editing

1. Read the root AGENTS.md
2. Identify every file or folder you expect to touch
3. Walk from the repository root to each target path
4. Read every AGENTS.md found along each route
5. If a parent AGENTS.md lists a child AGENTS.md whose scope contains the path, read that child and
   continue from there
6. Use the nearest AGENTS.md as the local contract and parent docs for repo-wide rules
7. If docs conflict, the closer doc controls local work details, but no child doc may weaken DOX

Do not rely on memory. Re-read the applicable DOX chain in the current session before editing.

## Update After Editing

Every meaningful change requires a DOX pass before the task is done.

Update the closest owning AGENTS.md when a change affects:

- purpose, scope, ownership, or responsibilities
- durable structure, contracts, workflows, or operating rules
- required inputs, outputs, permissions, constraints, side effects, or artifacts
- user preferences about behavior, communication, process, organization, or quality
- AGENTS.md creation, deletion, move, rename, or index contents

Update parent docs when parent-level structure, ownership, workflow, or child index changes. Update
child docs when parent changes alter local rules. Correct stale or contradictory text immediately, and move its history to `NOTES.md` rather than deleting it; a discarded idea or replaced design is deleted outright, not archived: git keeps it (the owner, 2026-10-08).
Small edits that do not change behavior or contracts may leave docs unchanged, but the DOX pass
still must happen.

## Hierarchy

- Root AGENTS.md is the DOX rail
- Child AGENTS.md files own domain-specific instructions and their own Child DOX Index
- Each parent explains what its direct children cover and what stays owned by the parent
- The closer a doc is to the work, the more specific and practical it must be

## Child Doc Shape

- Create a child AGENTS.md when a folder becomes a durable boundary with its own purpose, rules,
  responsibilities, workflow, materials, or quality standards
- Work Guidance must reflect current project standards or user instructions; leave it empty if
  there are none yet
- Verification must reflect an existing check; leave it empty until one exists

Default section order: Purpose · Ownership · Local Contracts · Work Guidance · Verification ·
Child DOX Index

## Style

- Keep docs concise, current, and operational
- Document stable contracts, not diary entries
- **A value the code holds is named, not copied** (the owner, 2026-09-24: *"Why are you writing the
  opening pages size in such detail. Is that not already described in the code?"*). A size a test
  derives — an opening size, a minimum, a card floor — or a constant the code declares is stated in
  DOX as its rule, its constant and the test that holds it, never its number: a copied number goes
  stale the day the code moves. Two exceptions: the design system states its own tokens and
  rules, because it is the normative source the code implements; and a plan's revision history
  records what was measured when — a dated record, not the current value
- Put broad rules in parent docs and concrete details in child docs
- Prefer direct bullets with explicit names
- Do not duplicate rules across many files unless each scope needs a local version
- Keep AGENTS.md current: correct a stale note and move its history to `NOTES.md` instead of explaining it here;
  a discarded idea is deleted, never kept as history
- Trim obvious statements, repeated rules, misplaced detail, and warnings for risks that no longer
  exist

## Closeout

1. Re-check changed paths against the DOX chain
2. Update nearest owning docs and any affected parents or children
3. Refresh every affected Child DOX Index
4. Correct stale or contradictory text; move the reasoning still in force to `NOTES.md`, and delete a
   discarded idea outright
5. Run existing verification when relevant
6. Report any docs intentionally left unchanged and why

---

---

# Purpose

**mxm-model-drums** is an MXM instrument: Sixteen-slot realistic drum instrument, synthesized.

It is one of the MXM products, each in its own repository under
[github.com/mxm-audio](https://github.com/mxm-audio), built on the MIT-licensed
[mxm-kit](https://github.com/mxm-audio/mxm-kit) — the design system, keyboard navigation, presets,
modulation, the control map and the checks every plugin shares. Until 2026-10 all of it was one
repository, the monorepo. This repository's own `plans/` begin after the split; any other
`plans/plan-…` cited here with no repository named is one of the monorepo's design documents,
which are not in this repository.

Reference-quality open source: clarity beats cleverness, and every nontrivial algorithm names the
technique or paper it comes from.

# Ownership

- `docs/drum-synthesis.md`: the Ringing kick's synthesis as a technique, Targeted Wavetable
  Filtering (TWF). A guide, owned here since the split (2026-10-06).
- `docs/adding-a-drum-model.md`: the route from a recorded drum to a model a slot plays. A guide, owned here since the split (2026-10-06).
- `docs/modelling-a-cymbal.md`: the cymbal's branch of that route, the checks before a page reaches
  the owner, and why Big Rusty's cymbals took four pages (2026-10-12).
- `docs/hand-tuning-a-drum.md`: tuning a drum's sound by hand against its recording: the loop, the
  readings, the patch's levers and what they found on Big Rusty's kick and snare (2026-10-14) and
  the kit's articulations (2026-10-16; the owner's second notes on them 2026-10-17, his third
  2026-10-20: raised lines, table lines heard as dings, the sizzle takes' late rivets; his fourth
  2026-10-21: the octaves under the bands, tables off at −80 dB and at full level from 0 ms, exact
  give-backs).
- `plans/`: the plans of work since the split. `plan-synth-snare.md` is the snare by TWF, and the
  tool that builds a TWF patch from a recorded drum (2026-10-08). `plan-drum-machine-models.md` is
  the 808 and 909 cymbals and the 909 bass drum, from their recordings: scaffolded, not built, and
  waiting until after the first release (2026-10-25).
Root owns `Cargo.toml`, `Cargo.lock`, `LICENSE`, `NOTICE.md`, `TRADEMARKS.md`, `README.md`,
`CONTRIBUTING.md`, `.cargo/`, `.github/`, `bundler.toml` and `xtask/`; a `test-bundles.txt` would
join them if a test here loaded another product's bundle (none does since the split, 2026-10-06).
Each folder with an `AGENTS.md` owns its contents; the index is below.

**Dependencies follow each repository's `main`, and `Cargo.lock` pins the exact commit.** The kit comes from mxm-kit's
`main`, another product's crates from its repository's `main`, and nice-plug and
egui-baseview from their MXM forks (`[patch.crates-io]`).

**Two tiers of tests.** `cargo test` builds the plugin and its DSP only — the loop for a
change. `plugins/mxm-model-drums/host-tests` loads the release bundle through MXM Player: it
is a separate package so the fast tier never builds the player.

## Windows, Linux and macOS — all three, always

**An absolute requirement.** Everything here runs on all three; a change that works on one and
breaks another is a broken change. CI builds and tests on all three when started by hand (see
*Verification*).

- **Anything platform-specific is `cfg`-gated with every arm implemented**, never one arm and a
  silent nothing elsewhere.
- **Linux needs system libraries** the other two carry in their SDKs — ALSA (and JACK) for audio,
  and X11, xkbcommon and a GL loader for the window.
- **A dependency that does not support all three cannot be taken**, whatever else it offers.

## MSRV is per crate

| Crate | MSRV | Why |
|---|---|---|
| `crates/mxm-model-drums-dsp` | **1.87** | Runtime dependencies `mxm-modulation`, `mxm-part-routing`, `mxm-rng`, `mxm-dsp` and `mxm-drum-engine` only, all framework-free kit crates at this floor (`mxm-drum-engine` builds on three of the others); the plugin's sixteen-slot engine and its Ringing kick, and the P1a spike's struck membrane. **Verified on 1.87**, library |
| `plugins/mxm-model-drums` | **1.95** | Its paged sixteen-slot editor pulls in egui; depends on `mxm-model-drums-dsp`, which stays at 1.87 |

## Licensing

**GPL-3.0-or-later** (`LICENSE`). `NOTICE.md` lists the third-party code in its builds. The MXM
name and logo are not covered by the licence: see `TRADEMARKS.md`.

- **MPL-2.0 is accepted** for symphonia, through `mxm-audio-file-decode` only, used unmodified;
  never vendor, patch or modify an MPL crate.
- Check the licence before porting any algorithm, and record source and licence in a comment at
  the top of the file. Cite techniques even when the implementation is original.

## Research citations

A citation written `` `research:<path>` `` names a page in MXM's private research repository. It
is plain text in a code span, never a link, and nothing here depends on it at build or test
time. Facts, numbers, our own measurements and short quotations cross into this repository;
third-party files, images and verbatim text never do.

# Verification

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test                                   # the fast tier: the plugin and its DSP
cargo xtask bundle mxm-model-drums --release
cargo test -p mxm-model-drums-host-tests            # the slow tier: through MXM Player
```

CI runs the same on Windows, macOS and Linux, only when started by hand (the owner, 2026-10-06). Before a push, run the first three on Windows; Linux and macOS
are checked later, together.

# Child DOX Index

| Doc | Scope |
|---|---|
| [`crates/mxm-model-drums-dsp/AGENTS.md`](crates/mxm-model-drums-dsp/AGENTS.md) | mxm-model-drums' DSP: the sixteen-slot engine (a silent one rests a stretch at once), its models built when a slot asks for them, the TWF snare, the Damped kick, Big Rusty's kit (models 6–21, its articulations 22–60) and the Ringing kick (the synthesized kick at its tuned reference, twenty general controls), beside the plan's P1a impact spike: air-loaded batter and resonant heads coupled by the shell's air, a Hunt–Crossley striker, the calibrated glide and upward cascade, dense residual, snare wires and near-field microphone, and the reference kick and snare fitted to research-only recordings; the TWF build that drafts a drum from its takes and solves its levels on its parts (the twf-resolver, `--solve yes`), and the tools that check it |
| [`plugins/AGENTS.md`](plugins/AGENTS.md) | Shared plugin conventions: nice-plug, the init patch, presets, `process()` rules, the editor contract, and installing a bundle in a DAW |
| [`plugins/mxm-model-drums/AGENTS.md`](plugins/mxm-model-drums/AGENTS.md) | Model-drums identity, the 651 permanent parameters (twenty general controls and four routes a slot, and Resample), Kit/chromatic event ownership read at the strike, two output layouts, Init and the fifty factory kits, slot names and the host's note names, Resample and the sample pack, telemetry, and the reflowing editor with the model's names and route rows; bundled and validated |
