//! Reader and validator for themes in the Cocoon format (see `docs/spec/cocoon-theme.md`).
//!
//! The crate turns a `theme.json` into a typed [`ThemeManifest`], reads an unpacked theme folder
//! into a [`ThemePackage`], imports ZIP files safely, validates everything into a list of
//! structured [`Issue`]s (codes, never sentences) and resolves which layer serves each asset.
#![warn(
    missing_docs,
    clippy::missing_docs_in_private_items,
    clippy::too_many_lines,
    clippy::cognitive_complexity
)]

#[macro_use]
mod enums;
mod asset_pack;
mod color_scheme;
mod colour;
mod error;
mod fsutil;
mod issue;
mod layer_set;
mod layers;
mod manifest;
mod music;
mod package;
mod reader;
mod settings;
mod sounds;
pub mod synth;
mod validate;
mod wallpaper;
pub use wallpaper::WALLPAPER_EXTENSIONS;
mod zip_export;
mod zip_import;

pub use asset_pack::{
    list_installed, read_pack_content, resolve_music_file, validate_pack, AssetPack,
    InstalledContent, PackMeta,
};
pub use color_scheme::{ColorKey, ColorScheme};
pub use colour::{ColourError, Rgba};
pub use enums::StringEnum;
pub use error::ThemeError;
pub use issue::{Issue, IssueCode, Severity};
pub use layer_set::{
    read_theme_layers, LayerSet, FOLDER_ART_EXTENSIONS, GLOBAL_OVERLAY_ID,
    SPECIAL_SMART_FOLDER_TYPES,
};
pub use layers::{resolve_slot, slots_of_package, LayerSource, Resolution, SourceLevel};
pub use manifest::{
    parse_manifest, AssetCategory, AssetRef, ManifestOutcome, ThemeManifest, ThemeMode,
};
pub use music::{MusicConfig, MusicMode, PlaybackMode, ScheduleEntry};
pub use package::{find_themes, read_package, FolderArt, OverlayArt, ThemePackage};
pub use settings::{
    CursorStyle, DockIconShape, HeroDisplayStyle, HeroGradientStyle, IconStyle, Settings,
    SurfaceMaterial,
};
pub use sounds::{SoundAction, SOUND_EXTENSIONS};
pub use validate::{validate_package, validate_text};
pub use zip_export::{export_zip, ExportFolder};
pub use zip_import::{import_zip, import_zip_with_limits, ZipLimits};
