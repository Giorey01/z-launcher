//! The fake client: exact addresses, binary bodies and downloads to a file.

use zl_net::{HttpClient, HttpError, MockHttpClient};

/// An exact address answers only itself, while a pattern answers every address that contains it.
#[test]
fn an_exact_address_does_not_answer_longer_ones() -> Result<(), HttpError> {
    let mock = MockHttpClient::new();
    mock.register_exact("https://host/folder/", "listing");
    mock.register("other", "pattern");
    assert_eq!(mock.get("https://host/folder/", &[])?.body, "listing");
    assert!(matches!(
        mock.get("https://host/folder/file.png", &[]),
        Err(HttpError::Status(404))
    ));
    assert_eq!(mock.get("https://host/other/file", &[])?.body, "pattern");
    Ok(())
}

/// A binary body is served as it is to `get_bytes` and to a download to a file, which leaves no
/// `.part` behind.
#[test]
fn binary_bodies_reach_bytes_and_files() -> Result<(), Box<dyn std::error::Error>> {
    let mock = MockHttpClient::new();
    let body = [0u8, 159, 146, 150, 255];
    mock.register_bytes("blob.zip", &body);
    assert_eq!(mock.get_bytes("https://host/blob.zip", &[])?, body);
    let dir = tempfile::tempdir()?;
    let dest = dir.path().join("sub/blob.zip");
    let size = mock.get_to_file("https://host/blob.zip", &dest, &[])?;
    assert_eq!(size, 5);
    assert_eq!(std::fs::read(&dest)?, body);
    assert!(!dir.path().join("sub/blob.zip.part").exists());
    assert!(matches!(
        mock.get_to_file("https://host/none", &dir.path().join("none"), &[]),
        Err(HttpError::Status(404))
    ));
    assert!(!dir.path().join("none").exists());
    Ok(())
}
