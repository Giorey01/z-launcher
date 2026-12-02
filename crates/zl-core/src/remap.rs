//! Button remapping per controller (RF-38): which button each physical button of one
//! controller acts as in the launcher. Emulators keep their own mapping; this only changes what
//! the launcher sees.
//!
//! A remapping is always a permutation of the buttons: giving a physical button a new role
//! hands its old role to the button that had the new one, so no role is lost and no two buttons
//! share one. Only the buttons moved from their own place are stored.

use std::collections::BTreeMap;

use crate::error::CoreError;
use crate::Service;

/// Longest controller key the app may send (vendor and product ids, or a device name).
const MAX_CONTROLLER_KEY: usize = 128;

/// A button the launcher reads from a controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PadButton {
    /// The bottom face button (confirm).
    A,
    /// The right face button (back).
    B,
    /// The left face button.
    X,
    /// The top face button (menu).
    Y,
    /// Left bumper.
    L1,
    /// Right bumper.
    R1,
    /// Left trigger, when it reports as a button.
    L2,
    /// Right trigger, when it reports as a button.
    R2,
    /// Start.
    Start,
    /// Select (Back, View, Minus).
    Select,
    /// Left stick press.
    L3,
    /// Right stick press.
    R3,
}

impl PadButton {
    /// Every button, in the order the settings list them.
    pub const ALL: [PadButton; 12] = [
        PadButton::A,
        PadButton::B,
        PadButton::X,
        PadButton::Y,
        PadButton::L1,
        PadButton::R1,
        PadButton::L2,
        PadButton::R2,
        PadButton::Start,
        PadButton::Select,
        PadButton::L3,
        PadButton::R3,
    ];

    /// The name stored in the database.
    pub fn as_str(self) -> &'static str {
        match self {
            PadButton::A => "A",
            PadButton::B => "B",
            PadButton::X => "X",
            PadButton::Y => "Y",
            PadButton::L1 => "L1",
            PadButton::R1 => "R1",
            PadButton::L2 => "L2",
            PadButton::R2 => "R2",
            PadButton::Start => "START",
            PadButton::Select => "SELECT",
            PadButton::L3 => "L3",
            PadButton::R3 => "R3",
        }
    }

    /// Reads a stored name back.
    pub fn parse(text: &str) -> Option<PadButton> {
        PadButton::ALL.into_iter().find(|b| b.as_str() == text)
    }
}

/// One moved button: `physical` acts as `logical`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Remap {
    /// The button pressed.
    pub physical: PadButton,
    /// The button the launcher sees.
    pub logical: PadButton,
}

/// The role of every button under `moved` (a missing button keeps its own).
fn roles(moved: &[Remap]) -> BTreeMap<PadButton, PadButton> {
    let mut map: BTreeMap<PadButton, PadButton> = PadButton::ALL.iter().map(|b| (*b, *b)).collect();
    for r in moved {
        map.insert(r.physical, r.logical);
    }
    map
}

/// `moved` after `physical` takes the role `logical`: the button that had `logical` gets the old
/// role of `physical`, so the result stays a permutation. Buttons back in their own place drop.
pub fn assign(moved: &[Remap], physical: PadButton, logical: PadButton) -> Vec<Remap> {
    let mut map = roles(moved);
    let old = map[&physical];
    if let Some((&holder, _)) = map.iter().find(|(_, role)| **role == logical) {
        map.insert(holder, old);
    }
    map.insert(physical, logical);
    map.into_iter()
        .filter(|(p, l)| p != l)
        .map(|(physical, logical)| Remap { physical, logical })
        .collect()
}

/// Whether `moved` gives every role to exactly one button (what a stored remapping must be).
fn is_permutation(moved: &[Remap]) -> bool {
    let map = roles(moved);
    let mut seen: Vec<PadButton> = map.values().copied().collect();
    seen.sort();
    seen.dedup();
    seen.len() == PadButton::ALL.len()
}

/// The controller key as stored, or `InvalidInput` when it is empty or too long.
fn controller_key(controller: &str) -> Result<&str, CoreError> {
    let key = controller.trim();
    if key.is_empty() || key.len() > MAX_CONTROLLER_KEY {
        return Err(CoreError::InvalidInput);
    }
    Ok(key)
}

impl Service {
    /// The moved buttons of `controller`. Rows that do not form a permutation (written by hand
    /// or by an older version) are ignored as a whole.
    pub fn controller_remap(&self, controller: &str) -> Result<Vec<Remap>, CoreError> {
        let key = controller_key(controller)?;
        let moved: Vec<Remap> = self
            .db()
            .controller_remaps(key)?
            .into_iter()
            .filter_map(|(p, l)| {
                Some(Remap {
                    physical: PadButton::parse(&p)?,
                    logical: PadButton::parse(&l)?,
                })
            })
            .collect();
        Ok(if is_permutation(&moved) {
            moved
        } else {
            Vec::new()
        })
    }

    /// Makes the physical button `physical` of `controller` act as `logical` (see [`assign`]);
    /// returns the new remapping.
    pub fn assign_button(
        &self,
        controller: &str,
        physical: PadButton,
        logical: PadButton,
    ) -> Result<Vec<Remap>, CoreError> {
        let key = controller_key(controller)?;
        let next = assign(&self.controller_remap(key)?, physical, logical);
        let pairs: Vec<(&str, &str)> = next
            .iter()
            .map(|r| (r.physical.as_str(), r.logical.as_str()))
            .collect();
        self.db().set_controller_remaps(key, &pairs)?;
        Ok(next)
    }

    /// Puts every button of `controller` back in its own place.
    pub fn reset_controller_remap(&self, controller: &str) -> Result<(), CoreError> {
        let key = controller_key(controller)?;
        self.db().set_controller_remaps(key, &[])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The role of `physical` under `moved`.
    fn role(moved: &[Remap], physical: PadButton) -> PadButton {
        roles(moved)[&physical]
    }

    /// Giving B the role of A swaps them; moving A back to A clears both.
    #[test]
    fn assigning_swaps_and_undoes() {
        let swapped = assign(&[], PadButton::B, PadButton::A);
        assert_eq!(role(&swapped, PadButton::B), PadButton::A);
        assert_eq!(role(&swapped, PadButton::A), PadButton::B);
        assert_eq!(swapped.len(), 2);
        assert!(assign(&swapped, PadButton::A, PadButton::A).is_empty());
    }

    /// A chain of assignments stays a permutation and keeps every role somewhere.
    #[test]
    fn chains_stay_permutations() {
        let mut moved = Vec::new();
        for (p, l) in [
            (PadButton::X, PadButton::A),
            (PadButton::Start, PadButton::X),
            (PadButton::L3, PadButton::Select),
            (PadButton::X, PadButton::B),
        ] {
            moved = assign(&moved, p, l);
            assert!(is_permutation(&moved), "{moved:?}");
            assert_eq!(role(&moved, p), l);
        }
        assert!(!is_permutation(&[Remap {
            physical: PadButton::A,
            logical: PadButton::B,
        }]));
    }

    /// Every name reads back as its button.
    #[test]
    fn names_round_trip() {
        for b in PadButton::ALL {
            assert_eq!(PadButton::parse(b.as_str()), Some(b));
        }
        assert_eq!(PadButton::parse("a"), None);
    }
}
