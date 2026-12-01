//! Button remapping per controller (RF-38): kept per controller, a permutation after every
//! change, and reset as a whole.

use zl_core::{CoreError, PadButton, Remap, Service};

/// Result type of the tests.
type Res = Result<(), Box<dyn std::error::Error>>;

/// The remapping of one controller is kept apart from another's and survives a reopen.
#[test]
fn remaps_are_per_controller_and_kept() -> Res {
    let dir = tempfile::tempdir()?;
    {
        let svc = Service::open(dir.path())?;
        assert!(svc.controller_remap("045e:028e")?.is_empty());
        let moved = svc.assign_button("045e:028e", PadButton::B, PadButton::A)?;
        assert_eq!(moved.len(), 2);
        svc.assign_button("057e:2009", PadButton::Start, PadButton::Select)?;
    }
    let svc = Service::open(dir.path())?;
    let xbox = svc.controller_remap(" 045e:028e ")?;
    assert!(xbox.contains(&Remap {
        physical: PadButton::B,
        logical: PadButton::A
    }));
    assert!(xbox.contains(&Remap {
        physical: PadButton::A,
        logical: PadButton::B
    }));
    assert_eq!(svc.controller_remap("057e:2009")?.len(), 2);
    svc.reset_controller_remap("045e:028e")?;
    assert!(svc.controller_remap("045e:028e")?.is_empty());
    assert_eq!(
        svc.controller_remap("057e:2009")?.len(),
        2,
        "the other one stays"
    );
    assert_eq!(svc.controller_remap("  "), Err(CoreError::InvalidInput));
    assert_eq!(
        svc.assign_button(&"x".repeat(200), PadButton::A, PadButton::B),
        Err(CoreError::InvalidInput)
    );
    Ok(())
}
