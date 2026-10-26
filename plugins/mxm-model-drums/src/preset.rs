//! Collection preset integration: Init, generated from the parameter defaults, and the fifty
//! factory kits on the models in the plugin (the owner, 2026-10-25), compiled in. Their design, the
//! generator that writes their files and the checks that hold them are `kits.rs`.

use std::sync::RwLock;

use mxm_preset::{Instrument, PresetIdentity};

use crate::params::{GLOBAL_IDS, MxmModelDrumsParams, slot_ids};

pub use mxm_preset::Library;

impl Instrument for MxmModelDrumsParams {
    fn clap_id(&self) -> &'static str {
        crate::CLAP_ID
    }

    fn parameters(&self) -> Vec<(&'static str, &dyn mxm_params::ErasedParam)> {
        let mut out = Vec::with_capacity(651);
        for (slot, params) in self.slots.iter().enumerate() {
            out.extend(slot_ids(slot).iter().copied().zip(params.parameters()));
        }
        let globals: [&dyn mxm_params::ErasedParam; 11] = [
            &self.master,
            &self.lfo1_rate,
            &self.lfo1_shape,
            &self.lfo1_sync,
            &self.lfo2_rate,
            &self.lfo2_shape,
            &self.lfo2_sync,
            &self.lfo3_rate,
            &self.lfo3_shape,
            &self.lfo3_sync,
            &self.resample,
        ];
        out.extend(GLOBAL_IDS.into_iter().zip(globals));
        out
    }

    fn identity(&self) -> &RwLock<PresetIdentity> {
        &self.preset
    }

    fn factory_files(&self) -> &'static [(&'static str, &'static str)] {
        FACTORY_FILES
    }

    fn is_instance_setting(&self, id: &str) -> bool {
        // Where a slot is heard and which channel plays it belong to the session, not the kit; so
        // does Resample: loading a kit while frozen changes the kit and leaves the mode alone.
        id.starts_with("output_") || id.starts_with("midi_channel_") || id == "resample"
    }

    /// A kit load or Init: the drums changed, so every slot goes back to the name it is given
    /// (`crate::slot_names`; the drum machine's rule, 2026-10-14). The names are the song's, never a
    /// kit's.
    fn patch_replaced(&self) {
        crate::slot_names::clear(self);
    }
}

/// Every factory kit, compiled in, in `kits.rs`'s order.
pub const FACTORY_FILES: &[(&str, &str)] = &[
    ("Open Studio", include_str!("../presets/open-studio.json")),
    (
        "Tight Session",
        include_str!("../presets/tight-session.json"),
    ),
    ("Arena Rock", include_str!("../presets/arena-rock.json")),
    (
        "Rehearsal Room",
        include_str!("../presets/rehearsal-room.json"),
    ),
    ("Funk Pocket", include_str!("../presets/funk-pocket.json")),
    ("Warm Soul", include_str!("../presets/warm-soul.json")),
    (
        "Muffled Seventies",
        include_str!("../presets/muffled-seventies.json"),
    ),
    ("Big Eighties", include_str!("../presets/big-eighties.json")),
    ("Fast Punk", include_str!("../presets/fast-punk.json")),
    ("Heavy Steel", include_str!("../presets/heavy-steel.json")),
    ("Dry Indie", include_str!("../presets/dry-indie.json")),
    ("Polished Pop", include_str!("../presets/polished-pop.json")),
    (
        "Dusty Hip-Hop",
        include_str!("../presets/dusty-hip-hop.json"),
    ),
    ("Crate Digger", include_str!("../presets/crate-digger.json")),
    ("One Drop", include_str!("../presets/one-drop.json")),
    ("Timbale Rims", include_str!("../presets/timbale-rims.json")),
    ("Brush Train", include_str!("../presets/brush-train.json")),
    ("Sixties Pop", include_str!("../presets/sixties-pop.json")),
    (
        "Street Parade",
        include_str!("../presets/street-parade.json"),
    ),
    ("Shuffle Club", include_str!("../presets/shuffle-club.json")),
    ("Disco Floor", include_str!("../presets/disco-floor.json")),
    ("Break Loop", include_str!("../presets/break-loop.json")),
    ("Jungle Speed", include_str!("../presets/jungle-speed.json")),
    ("Lo-Fi Den", include_str!("../presets/lo-fi-den.json")),
    ("Jazz Cellar", include_str!("../presets/jazz-cellar.json")),
    ("Bebop Small", include_str!("../presets/bebop-small.json")),
    ("Brush Ballad", include_str!("../presets/brush-ballad.json")),
    ("Brush Swing", include_str!("../presets/brush-swing.json")),
    ("Mallet Rolls", include_str!("../presets/mallet-rolls.json")),
    ("Concert Hall", include_str!("../presets/concert-hall.json")),
    (
        "Cymbal Garden",
        include_str!("../presets/cymbal-garden.json"),
    ),
    ("Rim Shop", include_str!("../presets/rim-shop.json")),
    ("Soft Touch", include_str!("../presets/soft-touch.json")),
    ("Tuned Toms", include_str!("../presets/tuned-toms.json")),
    ("Sub Boom", include_str!("../presets/sub-boom.json")),
    ("Toy Box", include_str!("../presets/toy-box.json")),
    ("Giant Kit", include_str!("../presets/giant-kit.json")),
    ("Laser Toms", include_str!("../presets/laser-toms.json")),
    ("Clockwork", include_str!("../presets/clockwork.json")),
    ("Metal Shop", include_str!("../presets/metal-shop.json")),
    (
        "Gongs and Bells",
        include_str!("../presets/gongs-and-bells.json"),
    ),
    ("Wobble Room", include_str!("../presets/wobble-room.json")),
    ("Living Kit", include_str!("../presets/living-kit.json")),
    ("Dark Matter", include_str!("../presets/dark-matter.json")),
    ("Glass House", include_str!("../presets/glass-house.json")),
    ("Swells", include_str!("../presets/swells.json")),
    ("Iron Works", include_str!("../presets/iron-works.json")),
    ("Trash Can", include_str!("../presets/trash-can.json")),
    ("Choke Kit", include_str!("../presets/choke-kit.json")),
    (
        "Dynamic Range",
        include_str!("../presets/dynamic-range.json"),
    ),
];

#[cfg(test)]
mod kits;

#[cfg(test)]
mod tests {
    use super::*;
    use nice_plug::prelude::Params;

    /// Presets write every parameter the host sees, each under its own ID: the same name and the
    /// same default as the host's parameter of that ID.
    /// **Every stored `text` is this plugin's own formatting of the `v` beside it**
    /// (`mxm_preset::stale_factory_texts`).
    #[test]
    fn every_factory_text_is_this_plugins_formatting_of_its_value() {
        let stale = mxm_preset::stale_factory_texts(&MxmModelDrumsParams::default());
        assert!(
            stale.is_empty(),
            "{} stale texts — regenerate the files:\n{}",
            stale.len(),
            stale.join("\n")
        );
    }

    #[test]
    fn presets_carry_every_host_parameter_under_its_own_id() {
        let params = MxmModelDrumsParams::default();
        let map = params.param_map();
        let preset = params.parameters();
        assert_eq!(preset.len(), map.len());
        for (id, param) in preset {
            let (_, ptr, _) = map
                .iter()
                .find(|(host, _, _)| host == id)
                .unwrap_or_else(|| panic!("no host parameter {id}"));
            // SAFETY: the pointer comes from `param_map` on `params`, which outlives this loop.
            let (name, default) = unsafe { (ptr.name(), ptr.default_normalized_value()) };
            assert_eq!(param.name(), name, "{id}");
            assert_eq!(param.default_normalised(), default, "{id}");
        }
    }
}
