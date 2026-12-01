//! The art a user can pick for a game: every stored file of a kind, plus the stills that also fit
//! as a hero (screenshots and the title screen), with the current choice marked.

use zl_db::{MediaKind, MediaRow, MediaSource};

use crate::error::CoreError;
use crate::Service;

/// One file the user can pick for a kind of art.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtChoice {
    /// Absolute path of the file.
    pub path: String,
    /// Where the file comes from (a still offered as a hero keeps its own source).
    pub source: MediaSource,
    /// The file the launcher shows now for this kind.
    pub shown: bool,
    /// The user picked it (a protected choice that imports and scraping keep).
    pub chosen: bool,
}

/// The kinds whose files also fit as `kind`, besides `kind` itself.
fn also_fits(kind: MediaKind) -> &'static [MediaKind] {
    match kind {
        MediaKind::Hero => &[MediaKind::Screenshot, MediaKind::TitleScreen],
        _ => &[],
    }
}

/// The choices of `kind` from the rows of a game (best first within each kind): the rows of the
/// kind first, the first of them shown, then the other fitting files not already listed.
fn choices_of(rows: &[MediaRow], kind: MediaKind) -> Vec<ArtChoice> {
    let mut out: Vec<ArtChoice> = rows
        .iter()
        .filter(|r| r.kind == kind)
        .enumerate()
        .map(|(i, r)| ArtChoice {
            path: r.path.clone(),
            source: r.source,
            shown: i == 0,
            chosen: r.protected,
        })
        .collect();
    for other in also_fits(kind) {
        for r in rows.iter().filter(|r| r.kind == *other) {
            if !out.iter().any(|c| c.path == r.path) {
                out.push(ArtChoice {
                    path: r.path.clone(),
                    source: r.source,
                    shown: false,
                    chosen: false,
                });
            }
        }
    }
    out
}

impl Service {
    /// The files the user can pick for one kind of art of a game, the one shown first.
    pub fn art_choices(&self, game_id: i64, kind: MediaKind) -> Result<Vec<ArtChoice>, CoreError> {
        let db = self.db();
        db.game(game_id)?.ok_or(CoreError::NotFound)?;
        Ok(choices_of(&db.game_media(game_id)?, kind))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stored row of game 1.
    fn row(kind: MediaKind, path: &str, source: MediaSource, protected: bool) -> MediaRow {
        MediaRow {
            game_id: 1,
            kind,
            path: path.to_string(),
            source,
            edit: None,
            protected,
        }
    }

    /// Hero choices list the heroes first (the best shown), then the stills, without repeating
    /// a still the user already picked as the hero.
    #[test]
    fn hero_choices_add_the_stills_once() {
        let rows = [
            row(MediaKind::Hero, "/s/shot1.png", MediaSource::User, true),
            row(MediaKind::Hero, "/h/fanart.png", MediaSource::Esde, false),
            row(MediaKind::Icon, "/i/cover.png", MediaSource::Esde, false),
            row(
                MediaKind::Screenshot,
                "/s/shot1.png",
                MediaSource::Esde,
                false,
            ),
            row(
                MediaKind::Screenshot,
                "/s/shot2.png",
                MediaSource::Esde,
                false,
            ),
            row(
                MediaKind::TitleScreen,
                "/t/title.png",
                MediaSource::Cocoon,
                false,
            ),
        ];
        let got = choices_of(&rows, MediaKind::Hero);
        let paths: Vec<_> = got.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "/s/shot1.png",
                "/h/fanart.png",
                "/s/shot2.png",
                "/t/title.png"
            ]
        );
        assert!(got[0].shown && got[0].chosen);
        assert!(got[1..].iter().all(|c| !c.shown && !c.chosen));
        assert_eq!(got[3].source, MediaSource::Cocoon);
    }

    /// A cover offers only covers; nothing stored gives nothing.
    #[test]
    fn icon_choices_are_only_covers() {
        let rows = [
            row(MediaKind::Icon, "/i/a.png", MediaSource::Cocoon, false),
            row(MediaKind::Icon, "/i/b.png", MediaSource::Esde, false),
            row(
                MediaKind::Screenshot,
                "/s/shot.png",
                MediaSource::Esde,
                false,
            ),
        ];
        let got = choices_of(&rows, MediaKind::Icon);
        assert_eq!(got.len(), 2);
        assert!(got[0].shown && !got[1].shown);
        assert!(choices_of(&rows, MediaKind::Logo).is_empty());
    }
}
