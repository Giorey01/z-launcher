//! Which family of face-button glyphs a controller should get.
//!
//! A pure lookup: the device's USB vendor id, product id and name go through the ordered rules of
//! `data/controllers.json`; the first rule that matches decides. Android hands the app these three
//! facts for every gamepad, built-in ones included.

use serde::Deserialize;

/// The rules shipped inside the app.
const EMBEDDED_RULES: &str = include_str!("../../../data/controllers.json");

/// The family of a controller's face buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GlyphFamily {
    /// Xbox: A B X Y.
    Xbox,
    /// PlayStation: cross, circle, square, triangle.
    Playstation,
    /// Nintendo: A B X Y with A and B (and X and Y) swapped in position.
    Nintendo,
}

/// One rule: a field left out matches anything, the name matches as a part of the device name.
#[derive(Debug, Deserialize)]
struct Rule {
    /// USB vendor id.
    vendor: Option<u32>,
    /// USB product id.
    product: Option<u32>,
    /// Part of the device name, in lower case.
    name: Option<String>,
    /// The family this rule gives.
    family: GlyphFamily,
}

/// The rule file.
#[derive(Debug, Deserialize)]
struct Rules {
    /// Family of a controller no rule knows (the Android layout is Xbox-like).
    default: GlyphFamily,
    /// Rules in order of priority.
    rules: Vec<Rule>,
}

impl Rule {
    /// Whether the rule fits the device.
    fn matches(&self, vendor: u32, product: u32, name: &str) -> bool {
        self.vendor.is_none_or(|v| v == vendor)
            && self.product.is_none_or(|p| p == product)
            && self
                .name
                .as_deref()
                .is_none_or(|n| name.to_lowercase().contains(n))
    }
}

/// The family for a device, from rule text. `None` when the text is not a rule file.
pub fn glyph_family_with(
    rules: &str,
    vendor: u32,
    product: u32,
    name: &str,
) -> Option<GlyphFamily> {
    let parsed: Rules = serde_json::from_str(rules).ok()?;
    let found = parsed
        .rules
        .iter()
        .find(|r| r.matches(vendor, product, name))
        .map_or(parsed.default, |r| r.family);
    Some(found)
}

/// The family for a device, with the shipped rules.
pub fn glyph_family(vendor: u32, product: u32, name: &str) -> GlyphFamily {
    glyph_family_with(EMBEDDED_RULES, vendor, product, name).unwrap_or(GlyphFamily::Xbox)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One case of the shared fixture.
    #[derive(Deserialize)]
    struct Case {
        /// Vendor id.
        vendor: u32,
        /// Product id.
        product: u32,
        /// Device name.
        name: String,
        /// Expected family.
        family: GlyphFamily,
    }

    /// The fixture file.
    #[derive(Deserialize)]
    struct Cases {
        /// Its cases.
        cases: Vec<Case>,
    }

    /// Every case of `fixtures/controllers/cases.json` gets its family.
    #[test]
    fn fixture_cases() -> Result<(), serde_json::Error> {
        let text = include_str!("../../../fixtures/controllers/cases.json");
        let file: Cases = serde_json::from_str(text)?;
        for c in file.cases {
            assert_eq!(
                glyph_family(c.vendor, c.product, &c.name),
                c.family,
                "{}",
                c.name
            );
        }
        Ok(())
    }

    /// The order of the rules decides: the first match wins, a later one never overrides it.
    #[test]
    fn first_rule_wins() {
        let rules = r#"{"default":"xbox","rules":[
            {"vendor":1,"family":"nintendo"},{"vendor":1,"family":"playstation"}]}"#;
        assert_eq!(
            glyph_family_with(rules, 1, 0, ""),
            Some(GlyphFamily::Nintendo)
        );
        assert_eq!(glyph_family_with(rules, 2, 0, ""), Some(GlyphFamily::Xbox));
    }

    /// Broken rule text is reported, not guessed.
    #[test]
    fn bad_rules_are_none() {
        assert_eq!(glyph_family_with("{", 1, 1, "x"), None);
    }
}
