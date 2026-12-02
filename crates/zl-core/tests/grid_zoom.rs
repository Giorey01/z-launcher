//! The zoom of the Home grid (RF-23): columns per level, the level a pinch lands on and the
//! order of the Home items kept per level. The cases are in `fixtures/grid-zoom` (the Kotlin
//! tests read the same file through the FFI).

use zl_core::{arrange, grid_columns, level_for_pinch, step_level, Service};

/// Result type of the tests.
type Res = Result<(), Box<dyn std::error::Error>>;

/// The fixture document.
fn fixture() -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/grid-zoom/grid_zoom.json");
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

/// The strings of a JSON array.
fn strings(value: &serde_json::Value) -> Vec<String> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// A pinch lands on the level the fixture says.
#[test]
fn pinch_lands_on_the_fixture_level() -> Res {
    let doc = fixture()?;
    for case in doc["pinch"].as_array().ok_or("pinch")? {
        let level = case["level"].as_u64().ok_or("level")? as u8;
        let scale = case["scale"].as_f64().ok_or("scale")? as f32;
        let expect = case["expect"].as_u64().ok_or("expect")? as u8;
        assert_eq!(level_for_pinch(level, scale), expect, "{case}");
    }
    Ok(())
}

/// A saved order is applied to the current items as the fixture says.
#[test]
fn saved_order_is_applied_to_the_current_items() -> Res {
    let doc = fixture()?;
    for case in doc["layout"].as_array().ok_or("layout")? {
        let got = arrange(&strings(&case["saved"]), &strings(&case["current"]));
        assert_eq!(got, strings(&case["expect"]), "{case}");
    }
    Ok(())
}

/// The default level is the grid the Home had before the zoom: three folder columns and five
/// game columns; zooming out never gives fewer columns, and the ends hold.
#[test]
fn levels_give_more_columns_going_out() {
    let default = grid_columns(zl_config::grid_zoom::DEFAULT_LEVEL);
    assert_eq!((default.folders, default.games), (3, 5));
    for level in 1..5 {
        let (near, far) = (grid_columns(level), grid_columns(level + 1));
        assert!(near.folders < far.folders && near.games < far.games);
    }
    assert_eq!(grid_columns(0), grid_columns(1));
    assert_eq!(grid_columns(200), grid_columns(5));
    assert_eq!(step_level(1, -1), 1);
    assert_eq!(step_level(5, 1), 5);
    assert_eq!(step_level(3, 1), 4);
    assert_eq!(step_level(3, -2), 1);
}

/// Each level keeps its own order; one with nothing saved follows the order the Home has now,
/// and forgetting an order goes back to it.
#[test]
fn each_level_keeps_its_own_order() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = Service::open(dir.path())?;
    let now: Vec<String> = ["w:clock", "nes", "snes", "gba"].map(String::from).to_vec();
    assert_eq!(svc.arranged_home(3, &now)?, now);
    let reordered: Vec<String> = ["gba", "w:clock", "snes"].map(String::from).to_vec();
    svc.set_home_layout(2, &reordered)?;
    assert_eq!(svc.home_layout(2)?, reordered);
    assert_eq!(
        svc.arranged_home(2, &now)?,
        ["gba", "w:clock", "snes", "nes"]
    );
    assert_eq!(svc.arranged_home(3, &now)?, now);
    svc.set_home_layout(2, &[])?;
    assert_eq!(svc.arranged_home(2, &now)?, now);
    Ok(())
}
