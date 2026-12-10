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

    /// The plugin's version, its `Plugin::VERSION`: its factory presets are installed for it.
    fn version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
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

    /// The installed set, but in a unit test the repository's, never the machine's.
    #[cfg(test)]
    fn factory_files(&self) -> Vec<(String, String)> {
        FACTORY_FILES
            .iter()
            .map(|(name, json)| ((*name).to_owned(), (*json).to_owned()))
            .collect()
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

/// The factory set as it ships, `(name, json)` in its order: the repository's `presets/`, which
/// is installed for the plugin's version and read there (`mxm_preset::factory_dir`). For the
/// tests, the integration tests and the audits; the plugin itself never reads it.
pub static FACTORY_FILES: std::sync::LazyLock<Vec<(&'static str, &'static str)>> =
    std::sync::LazyLock::new(|| {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("presets");
        mxm_preset::read_factory_dir(&folder)
            .into_iter()
            .map(|(file, json)| {
                let name = mxm_preset::Preset::parse(&json, crate::CLAP_ID)
                    .map_or(file, |preset| preset.name);
                (&*String::leak(name), &*String::leak(json))
            })
            .collect()
    });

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
