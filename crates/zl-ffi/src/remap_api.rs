//! The remapping half of the [`Core`] object: which button each physical button of one
//! controller acts as in the launcher (RF-38).

use zl_core as core;

use crate::core_object::Core;
use crate::error::CoreError;

/// Result of a core call.
type Res<T> = Result<T, CoreError>;

mirror_enum! {
    /// A button the launcher reads from a controller.
    RemapButton <=> core::PadButton { A, B, X, Y, L1, R1, L2, R2, Start, Select, L3, R3 }
}
mirror_record! {
    /// One moved button: `physical` acts as `logical`.
    Remap <=> core::Remap {
        /// The button pressed.
        plain physical: RemapButton,
        /// The button the launcher sees.
        plain logical: RemapButton,
    }
}

#[uniffi::export]
impl Core {
    /// The moved buttons of a controller (the app's key of the device).
    pub fn controller_remap(&self, controller: String) -> Res<Vec<Remap>> {
        let moved = self.service().controller_remap(&controller)?;
        Ok(moved.into_iter().map(Into::into).collect())
    }

    /// Makes `physical` act as `logical` on a controller; the button that had that role takes
    /// the old one of `physical`. Returns the new remapping.
    pub fn assign_button(
        &self,
        controller: String,
        physical: RemapButton,
        logical: RemapButton,
    ) -> Res<Vec<Remap>> {
        let moved = self
            .service()
            .assign_button(&controller, physical.into(), logical.into())?;
        Ok(moved.into_iter().map(Into::into).collect())
    }

    /// Puts every button of a controller back in its own place.
    pub fn reset_controller_remap(&self, controller: String) -> Res<()> {
        Ok(self.service().reset_controller_remap(&controller)?)
    }
}
