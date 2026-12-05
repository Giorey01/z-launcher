//! One call from "game + device state" to "intent or question": what the FFI exposes to Kotlin.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::db::PlatformDb;
use crate::detect::InstalledEmulator;
use crate::error::LaunchError;
use crate::launch::{build_launch, LaunchContext, LaunchIntent};
use crate::resolve::{ProfileRef, Resolution, ResolveInput, ResolvedBy};

/// A request to launch one game.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchRequest {
    /// What is known about the game; `platform` may be an alias or have any case.
    pub context: LaunchContext,
    /// Profile set on the game.
    #[serde(default)]
    pub game_override: Option<ProfileRef>,
    /// Profile set as the platform's default.
    #[serde(default)]
    pub platform_default: Option<ProfileRef>,
    /// Profiles by extension.
    #[serde(default)]
    pub extension_defaults: HashMap<String, ProfileRef>,
}

/// What to do for a [`LaunchRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Start this intent.
    Launch {
        /// The intent.
        intent: Box<LaunchIntent>,
        /// The profile it comes from.
        profile: ProfileRef,
        /// The step that chose the profile.
        by: ResolvedBy,
    },
    /// Ask the user to pick one of the candidates.
    NeedsChoice {
        /// Installed profiles that can launch the game.
        candidates: Vec<ProfileRef>,
    },
}

/// Tag that names an Android package (Cocoon's `.localgameid`). A format fact.
pub const ANDROID_PACKAGE_TAG: &str = "localgameid";

/// Tag that names the client chosen for a PC game (`droiddeck`, an emulator id). A format fact
/// of our own, written by the PC games pipeline (`docs/spec/pc-games.md`).
pub const PC_CLIENT_TAG: &str = "pc_client";

/// Tag that holds the Android path of a PC game's exe. A format fact of our own.
pub const PC_EXE_TAG: &str = "exe";

/// Tag that holds the container id (a number) a PC game runs in, for the clients that run games
/// in containers. A format fact of our own.
pub const PC_CONTAINER_TAG: &str = "pc_container";

/// Tag that holds the Android path of the `.desktop` shortcut written for a PC game. A format
/// fact of our own.
pub const PC_SHORTCUT_TAG: &str = "pc_shortcut";

/// Tag that holds the path of the exe relative to the game folder (`/` separators), written only
/// when the folder holds several candidates and the client has to be told which one to run
/// (`{pc_container_config}`). A format fact of our own.
pub const PC_EXE_REL_TAG: &str = "pc_exe_rel";

/// Emulator id of the profile reported for an Android app game; no real emulator may use it.
pub const ANDROID_APP_EMULATOR: &str = "android";

/// Profile id reported for an Android app game.
pub const ANDROID_APP_PROFILE: &str = "app";

/// Whether `value` reads as an Android package name: two or more dot-separated parts, each
/// starting with a letter and made of letters, digits and underscores.
fn is_package_name(value: &str) -> bool {
    let parts: Vec<&str> = value.split('.').collect();
    parts.len() >= 2
        && parts.iter().all(|part| {
            part.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

/// The launch of an Android app game: its launcher activity, in a new task.
fn android_app_outcome(package: &str) -> Outcome {
    Outcome::Launch {
        intent: Box::new(LaunchIntent {
            action: Some("android.intent.action.MAIN".into()),
            package: package.to_string(),
            categories: vec!["android.intent.category.LAUNCHER".into()],
            flags: vec!["new_task".into()],
            ..LaunchIntent::default()
        }),
        profile: ProfileRef {
            emulator: ANDROID_APP_EMULATOR.into(),
            profile: ANDROID_APP_PROFILE.into(),
            core: None,
        },
        by: ResolvedBy::AndroidApp,
    }
}

impl PlatformDb {
    /// Resolves the profile (RF-08) and builds the intent (RF-09). A game of a console whose
    /// `localgameid` tag names an Android package (a recomp or port filed under that console)
    /// starts that app, whatever emulator is configured. Platforms whose own tag files carry
    /// `localgameid` (Windows) keep resolving their emulators, which read the tag themselves.
    pub fn plan_launch(
        &self,
        installed: &[InstalledEmulator],
        request: &LaunchRequest,
    ) -> Result<Outcome, LaunchError> {
        let platform = self
            .platform(&request.context.platform)
            .ok_or_else(|| LaunchError::UnknownPlatform(request.context.platform.clone()))?;
        let package = request.context.tags.get(ANDROID_PACKAGE_TAG);
        if let Some(package) = package.filter(|p| self.is_android_app(&platform.id, p)) {
            return Ok(android_app_outcome(package));
        }
        if request.game_override.is_none() {
            if let Some(profile) = self.pc_client_profile(&platform.id, installed, request) {
                return self.launch_with(
                    profile,
                    ResolvedBy::PcClient,
                    installed,
                    request,
                    &platform.id,
                );
            }
        }
        let file_name = request
            .context
            .rom_path
            .rsplit('/')
            .next()
            .unwrap_or_default();
        let input = ResolveInput {
            platform: &platform.id,
            file_name,
            game_override: request.game_override.as_ref(),
            platform_default: request.platform_default.as_ref(),
            extension_defaults: &request.extension_defaults,
            installed,
        };
        match self.resolve_profile(&input)? {
            Resolution::NeedsChoice { candidates } => Ok(Outcome::NeedsChoice { candidates }),
            Resolution::Resolved { profile, by } => {
                self.launch_with(profile, by, installed, request, &platform.id)
            }
        }
    }

    /// The profile of the client a PC game's `pc_client` tag names, when the emulator is
    /// installed: its `pc_import.profile` if that one launches the game's platform, else the
    /// first of its profiles that does (a DroidDeck Steam game uses `droiddeck`, an exe
    /// `droiddeck-exe`). The per-game client beats the platform's order (RF-08 keeps the game
    /// override above it).
    fn pc_client_profile(
        &self,
        platform_id: &str,
        installed: &[InstalledEmulator],
        request: &LaunchRequest,
    ) -> Option<ProfileRef> {
        let client = request.context.tags.get(PC_CLIENT_TAG)?.trim();
        let emulator = self.emulator(client)?;
        if !installed.iter().any(|i| i.emulator == client) {
            return None;
        }
        let wanted = emulator
            .pc_import
            .as_ref()
            .and_then(|i| i.profile.as_deref());
        let fits = |p: &&crate::model::Profile| p.platforms.iter().any(|x| x == platform_id);
        // The import profile when it launches this platform; else any profile of the client that
        // does (a Steam game of the client's own library, imported from it, is not an exe).
        let profile = emulator
            .profiles
            .iter()
            .filter(fits)
            .find(|p| wanted.is_none_or(|w| p.id == w))
            .or_else(|| emulator.profiles.iter().find(fits))?;
        Some(ProfileRef::new(client, &profile.id, None))
    }

    /// Builds the intent of the chosen `profile` and wraps it in the outcome.
    fn launch_with(
        &self,
        profile: ProfileRef,
        by: ResolvedBy,
        installed: &[InstalledEmulator],
        request: &LaunchRequest,
        platform_id: &str,
    ) -> Result<Outcome, LaunchError> {
        let intent = self.intent_for(&profile, installed, request, platform_id)?;
        let mut profile = profile;
        if profile.core.is_some() && request.context.core.is_some() {
            profile.core.clone_from(&request.context.core);
        }
        Ok(Outcome::Launch {
            intent: Box::new(intent),
            profile,
            by,
        })
    }

    /// Whether a game of `platform` (id or alias) whose `localgameid` tag is `value` is an
    /// Android app filed under that console: the value reads as a package name and the
    /// platform's own tag files do not use `localgameid` for something else (Windows).
    pub fn is_android_app(&self, platform: &str, value: &str) -> bool {
        let own_tag = self
            .platform(platform)
            .is_some_and(|p| p.tag_files.iter().any(|t| t.key == ANDROID_PACKAGE_TAG));
        !own_tag && is_package_name(value)
    }

    /// Builds the intent of a resolved profile with the installed package.
    fn intent_for(
        &self,
        profile_ref: &ProfileRef,
        installed: &[InstalledEmulator],
        request: &LaunchRequest,
        platform_id: &str,
    ) -> Result<LaunchIntent, LaunchError> {
        let emulator = self
            .emulator(&profile_ref.emulator)
            .ok_or_else(|| LaunchError::UnknownEmulator(profile_ref.emulator.clone()))?;
        let profile = emulator
            .profiles
            .iter()
            .find(|p| p.id == profile_ref.profile)
            .ok_or_else(|| LaunchError::UnknownProfile {
                emulator: emulator.id.clone(),
                profile: profile_ref.profile.clone(),
            })?;
        let mut ctx = request.context.clone();
        ctx.platform = platform_id.to_string();
        ctx.core = ctx.core.or_else(|| profile_ref.core.clone());
        if ctx.package.is_none() {
            ctx.package = installed
                .iter()
                .find(|i| i.emulator == emulator.id)
                .and_then(|i| i.packages.first().cloned());
        }
        build_launch(emulator, profile, &ctx)
    }
}
