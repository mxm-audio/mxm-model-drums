//! Collection preset integration. v1 ships Init alone, generated from the parameter defaults (the
//! owner, 2026-09-30: "Lets wait with the presets. Just make an init patch"), a recorded deviation
//! from the fifty-kit floor until more models exist.

use std::sync::RwLock;

use mxm_preset::{Instrument, PresetIdentity};

use crate::params::{GLOBAL_IDS, MxmModelDrumsParams, slot_ids};

pub use mxm_preset::Library;

impl Instrument for MxmModelDrumsParams {
    fn clap_id(&self) -> &'static str {
        crate::CLAP_ID
    }

    fn parameters(&self) -> Vec<(&'static str, &dyn mxm_params::ErasedParam)> {
        let mut out = Vec::with_capacity(650);
        for (slot, params) in self.slots.iter().enumerate() {
            out.extend(slot_ids(slot).iter().copied().zip(params.parameters()));
        }
        let globals: [&dyn mxm_params::ErasedParam; 10] = [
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
        ];
        out.extend(GLOBAL_IDS.into_iter().zip(globals));
        out
    }

    fn identity(&self) -> &RwLock<PresetIdentity> {
        &self.preset
    }

    fn factory_files(&self) -> &'static [(&'static str, &'static str)] {
        &[]
    }

    fn is_instance_setting(&self, id: &str) -> bool {
        // Where a slot is heard and which channel plays it belong to the session, not the kit.
        id.starts_with("output_") || id.starts_with("midi_channel_")
    }
}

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
