//! A syntax error in a theme file carries the line and column where the parser stopped, so the app can
//! point at it; other problems have none.

use std::error::Error;

use zl_theme::{parse_manifest, IssueCode};

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// A trailing comma on the third line is reported at that line, not at the start of the file.
#[test]
fn invalid_json_has_its_line_and_column() -> Res {
    let text = "{\n  \"name\": \"X\",\n  \"version\": \"1\",\n}";
    let outcome = parse_manifest(text);
    let issue = outcome
        .issues
        .iter()
        .find(|i| i.code == IssueCode::InvalidJson)
        .ok_or("invalid json is reported")?;
    assert_eq!(issue.location, "$");
    assert_eq!(issue.line, 4, "serde stops at the closing brace");
    assert!(issue.column >= 1);
    Ok(())
}

/// A problem that is not a syntax error has no position.
#[test]
fn other_problems_have_no_position() -> Res {
    let outcome = parse_manifest("{\"name\": \"X\", \"bogus_key\": 1}");
    let issue = outcome
        .issues
        .iter()
        .find(|i| i.code == IssueCode::UnknownKey)
        .ok_or("unknown key is reported")?;
    assert_eq!((issue.line, issue.column), (0, 0));
    Ok(())
}
