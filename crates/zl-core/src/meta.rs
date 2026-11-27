//! Game metadata, overrides and gamelist exchange.

use zl_db::{GameMeta, MetaField};
use zl_media::display_title;
use zl_media::gamelist::{export_gamelist, GamelistEntry};

use crate::error::CoreError;
use crate::types::GameDetails;
use crate::Service;

impl Service {
    /// Loads complete game details including metadata and best media.
    pub fn game_details(&self, game_id: i64) -> Result<GameDetails, CoreError> {
        let db = self.db();
        let game = db.game(game_id)?.ok_or(CoreError::NotFound)?;
        let mut meta = db.game_meta(game_id)?.unwrap_or_default();
        let overrides = db.meta_overrides(game_id)?;
        drop(db);

        apply_overrides(&mut meta, &overrides);
        let media = self.game_media(game_id)?;
        let plat_id = self.canonical_id(&game.platform_id);
        let plat_name = self.platform_name(&plat_id);

        let title_override = overrides.iter().find(|o| o.field == MetaField::Title);
        let disp_title = match (title_override, &meta.title) {
            (Some(ov), _) => ov.value.clone(),
            (None, Some(catalogue)) if !catalogue.trim().is_empty() => display_title(catalogue),
            _ => display_title(&game.title),
        };

        Ok(build_game_details(
            game, plat_id, plat_name, disp_title, meta, media,
        ))
    }

    /// Sets a user override for a metadata field.
    pub fn set_game_override(
        &self,
        game_id: i64,
        field: MetaField,
        value: &str,
    ) -> Result<(), CoreError> {
        self.db().set_meta_override(game_id, field, value)?;
        Ok(())
    }

    /// Clears a user override for a metadata field.
    pub fn clear_game_override(&self, game_id: i64, field: MetaField) -> Result<(), CoreError> {
        self.db().clear_meta_override(game_id, field)?;
        Ok(())
    }

    /// Sets or clears the user rating of a game (0.0 to 5.0).
    pub fn set_game_rating(&self, game_id: i64, rating: Option<f32>) -> Result<(), CoreError> {
        let db = self.db();
        db.game(game_id)?.ok_or(CoreError::NotFound)?;
        match rating {
            Some(r) => {
                let clamped = r.clamp(0.0, 5.0);
                db.set_meta_override(game_id, MetaField::Rating, &format!("{:.1}", clamped))?;
            }
            None => db.clear_meta_override(game_id, MetaField::Rating)?,
        }
        Ok(())
    }

    /// Sets or clears a user title override for a game.
    pub fn set_game_title(&self, game_id: i64, title: Option<&str>) -> Result<(), CoreError> {
        let db = self.db();
        db.game(game_id)?.ok_or(CoreError::NotFound)?;
        match title.map(str::trim).filter(|s| !s.is_empty()) {
            Some(t) => db.set_meta_override(game_id, MetaField::Title, t)?,
            None => db.clear_meta_override(game_id, MetaField::Title)?,
        }
        Ok(())
    }

    /// Sets or clears a user description override for a game.
    pub fn set_game_description(
        &self,
        game_id: i64,
        description: Option<&str>,
    ) -> Result<(), CoreError> {
        let db = self.db();
        db.game(game_id)?.ok_or(CoreError::NotFound)?;
        match description.map(str::trim).filter(|s| !s.is_empty()) {
            Some(d) => db.set_meta_override(game_id, MetaField::Description, d)?,
            None => db.clear_meta_override(game_id, MetaField::Description)?,
        }
        Ok(())
    }

    /// Exports library games of a platform to an ES-DE gamelist.xml file.
    pub fn export_esde_gamelist(&self, platform_id: &str, out_path: &str) -> Result<(), CoreError> {
        let games = self.db().list_games_by_platform(platform_id)?;
        let mut entries = Vec::new();
        for g in games {
            let meta = self.db().game_meta(g.id)?.unwrap_or_default();
            entries.push(GamelistEntry {
                path: g.path,
                name: Some(g.title),
                desc: meta.description,
                image: None,
                marquee: None,
                video: None,
                release_date: meta.release_date,
                developer: meta.developer,
                publisher: meta.publisher,
                genre: meta.genres,
                players: meta.players.map(|p| p.to_string()),
                rating: meta.rating.map(|r| r / 5.0),
            });
        }
        let xml = export_gamelist(&entries).map_err(|_| CoreError::Io)?;
        std::fs::write(out_path, xml).map_err(|_| CoreError::Io)?;
        Ok(())
    }
}

/// Helper building [`GameDetails`] from records.
fn build_game_details(
    game: zl_db::Game,
    plat_id: String,
    plat_name: String,
    display_title: String,
    meta: GameMeta,
    media: crate::media::GameMedia,
) -> GameDetails {
    GameDetails {
        id: game.id,
        platform_id: plat_id,
        platform_name: plat_name,
        title: game.title,
        path: game.path,
        display_title,
        description: meta.description,
        release_date: meta.release_date,
        developer: meta.developer,
        publisher: meta.publisher,
        genres: meta.genres,
        players: meta.players,
        rating: meta.rating,
        icon: media.icon,
        hero: media.hero,
        logo: media.logo,
        screenshots: media.screenshots,
        video: media.video,
    }
}

/// Applies user overrides to stored metadata.
fn apply_overrides(meta: &mut GameMeta, overrides: &[zl_db::MetaOverride]) {
    for ov in overrides {
        match ov.field {
            MetaField::Title => {}
            MetaField::Description => meta.description = Some(ov.value.clone()),
            MetaField::ReleaseDate => meta.release_date = Some(ov.value.clone()),
            MetaField::Developer => meta.developer = Some(ov.value.clone()),
            MetaField::Publisher => meta.publisher = Some(ov.value.clone()),
            MetaField::Genres => meta.genres = Some(ov.value.clone()),
            MetaField::Players => meta.players = ov.value.parse().ok(),
            MetaField::Rating => meta.rating = ov.value.parse().ok(),
        }
    }
}
