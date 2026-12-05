package dev.zlauncher.ui.settings

import kotlin.math.roundToInt
import dev.zlauncher.core.nativecore.LogoAnimation
import dev.zlauncher.core.nativecore.HeroTransition
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.VerticalAlignTop
import androidx.compose.material.icons.rounded.Apps
import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.VolumeUp
import androidx.compose.material.icons.rounded.Animation
import androidx.compose.material.icons.rounded.Timer
import androidx.compose.material.icons.rounded.AspectRatio
import androidx.compose.material.icons.rounded.BlurOn
import androidx.compose.material.icons.rounded.CropFree
import androidx.compose.material.icons.rounded.Dock
import androidx.compose.material.icons.rounded.Gradient
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.GridOn
import androidx.compose.material.icons.rounded.Image
import androidx.compose.material.icons.rounded.Layers
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.Opacity
import androidx.compose.material.icons.rounded.PhotoSizeSelectLarge
import androidx.compose.material.icons.rounded.Speed
import androidx.compose.material.icons.rounded.ViewAgenda
import androidx.compose.material.icons.rounded.ViewCarousel
import androidx.compose.material.icons.rounded.Timer
import androidx.compose.material.icons.rounded.ViewStream
import androidx.compose.material.icons.rounded.Wallpaper
import androidx.compose.material.icons.rounded.ZoomIn
import androidx.compose.ui.graphics.vector.ImageVector
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.AnimationSpeed
import dev.zlauncher.core.nativecore.AssetCategory
import dev.zlauncher.core.nativecore.DockIconShape
import dev.zlauncher.core.nativecore.HeroDisplayStyle
import dev.zlauncher.core.nativecore.HeroGradientStyle
import dev.zlauncher.core.nativecore.MusicMode
import dev.zlauncher.core.nativecore.SingleRowStyle
import dev.zlauncher.core.nativecore.UserSettings
import dev.zlauncher.core.nativecore.Wallpaper
import dev.zlauncher.core.nativecore.WallpaperDisplay
import dev.zlauncher.ui.theme.ZTheme

private const val PERCENT = 100
private const val STEP_05 = 0.05f
private const val BLUR_MAX = 10f
private const val BLUR_STEP = 0.5f
private const val ROWS_MIN = 1f
private const val ROWS_MAX = 5f
private const val ROWS_STEP = 1f
private const val ICON_SCALE_MIN = 0.5f
private const val ICON_SCALE_MAX = 1.0f
private const val HOVER_SCALE_MIN = 0.5f
private const val HOVER_SCALE_MAX = 1.5f
private const val ROUNDNESS_MAX = 0.5f
private const val LOGO_SCALE_MIN = 0.1f
private const val LOGO_SCALE_MAX = 1.0f

/** Formats a float fraction as percentage text. */
private fun pct(v: Float): String = "${Math.round(v * PERCENT)}%"

private data class SubMeta(
    val id: String,
    val icon: ImageVector,
    val titleRes: Int,
    val subRes: Int? = null,
)

/** Shortest idle delay of the now playing screen on the slider (the core holds the same range). */
private const val MIN_IDLE_SECONDS = 3f

/** Longest idle delay of the now playing screen on the slider. */
private const val MAX_IDLE_SECONDS = 120f

/** Step of the idle delay slider, in seconds. */
private const val IDLE_STEP_SECONDS = 1f

/** Fewest apps the dock can hold (the core keeps the same range, `DOCK_APPS_RANGE`). */
private const val DOCK_APPS_MIN = 3f

/** Most apps the dock can hold. */
private const val DOCK_APPS_MAX = 8f

private data class SliderSpec(
    val value: Float,
    val min: Float,
    val max: Float,
    val step: Float = STEP_05,
    val label: String? = null,
)

/** Folder of the user's own wallpapers inside the data folder (`<data>/user/wallpapers/`), told apart from the theme's. */
private const val USER_WALLPAPER_DIR = "/user/wallpapers/"

/** What tells the two wallpaper rows apart: row id, icon, title and the screen. */
private data class WallRow(
    /** Row id. */
    val id: String,
    /** Icon at the left. */
    val icon: ImageVector,
    /** Title string. */
    val title: Int,
    /** The screen the wallpaper is for. */
    val display: WallpaperDisplay,
)

/**
 * Builds rows for Personalization subpages: glass, wallpapers, grid, icon style, hero, dock, sound,
 * jingles, animation, and now playing.
 */
class PersonalizationSubRows(
    private val model: SettingsModel,
    private val theme: ZTheme,
    private val context: Context,
) {
    private fun s(id: Int, vararg args: Any): String = context.getString(id, *args)

    private fun sliderRow(
        meta: SubMeta,
        spec: SliderSpec,
        onChange: (Float) -> Unit,
    ): SettingRow = SettingRow(
        id = meta.id,
        icon = meta.icon,
        title = s(meta.titleRes),
        subtitle = meta.subRes?.let { s(it) },
        control = Control.Slider(
            spec.value, spec.min, spec.max, spec.step,
            spec.label ?: pct(spec.value),
        ) { onChange(it) },
    )

    private fun toggleRow(
        meta: SubMeta,
        checked: Boolean,
        onToggle: (Boolean) -> Unit,
    ): SettingRow = SettingRow(
        id = meta.id,
        icon = meta.icon,
        title = s(meta.titleRes),
        subtitle = meta.subRes?.let { s(it) },
        control = Control.Switch(checked) { onToggle(it) },
    )

    /**
     * A dropdown row over [options], each value with the string of its name: kept in pairs so that a value can never
     * show the name of another, nor an option point past the values.
     */
    private fun <T> choiceRow(
        meta: SubMeta,
        options: List<Pair<T, Int>>,
        current: T,
        onSelect: (T) -> Unit,
    ): SettingRow {
        val selectedIdx = options.indexOfFirst { it.first == current }.coerceAtLeast(0)
        val dropdown = Control.Dropdown(options.map { s(it.second) }, selectedIdx) { i ->
            onSelect(options[i].first)
        }
        return SettingRow(meta.id, meta.icon, s(meta.titleRes), meta.subRes?.let { s(it) }, dropdown)
    }

    /** Glass options rows: blur, refraction, highlight, rim strength, tint, glass on tiles. */
    fun glassOptions(st: UserSettings): List<SettingRow> = listOf(
        sliderRow(
            SubMeta("blur", Icons.Rounded.BlurOn, R.string.st_glass_blur),
            SliderSpec(st.glassBlur, 0f, BLUR_MAX, BLUR_STEP, "${st.glassBlur}"),
        ) { v -> model.change { it.setGlassBlur(v) } },
        sliderRow(
            SubMeta("refraction", Icons.Rounded.Opacity, R.string.st_glass_refraction),
            SliderSpec(st.glassRefraction, 0f, 1f),
        ) { v -> model.change { it.setGlassRefraction(v) } },
        sliderRow(
            SubMeta("highlight", Icons.Rounded.Gradient, R.string.st_glass_highlight),
            SliderSpec(st.glassHighlight, 0f, 1f),
        ) { v -> model.change { it.setGlassHighlight(v) } },
        sliderRow(
            SubMeta("rim", Icons.Rounded.CropFree, R.string.st_glass_rim_strength),
            SliderSpec(st.glassRimStrength, 0f, 1f),
        ) { v -> model.change { it.setGlassRimStrength(v) } },
        sliderRow(
            SubMeta("tint", Icons.Rounded.Opacity, R.string.st_glass_tint),
            SliderSpec(st.glassTint, 0f, 1f),
        ) { v -> model.change { it.setGlassTint(v) } },
        toggleRow(
            SubMeta("tiles", Icons.Rounded.GridOn, R.string.st_glass_on_tiles, R.string.st_glass_on_tiles_sub),
            st.glassOnTiles,
        ) { v -> model.change { it.setGlassOnTiles(v) } },
    )

    /** Wallpaper rows: for each screen, the theme's wallpaper or a picture of the user's (which "own" picks). */
    fun wallpapers(): List<SettingRow> = listOf(
        wallpaperRow(WallRow("wall_main", Icons.Rounded.Wallpaper, R.string.st_wallpaper_main, WallpaperDisplay.MAIN), theme.wallpaperMain),
        wallpaperRow(WallRow("wall_ext", Icons.Rounded.Image, R.string.st_wallpaper_external, WallpaperDisplay.EXTERNAL), theme.wallpaperExternal),
    )

    /** One screen's wallpaper: a dropdown between the theme's and the user's own picture; the subtitle names the file. */
    private fun wallpaperRow(row: WallRow, shown: Wallpaper?): SettingRow {
        val own = shown?.path?.contains(USER_WALLPAPER_DIR) == true
        val name = shown?.path?.substringAfterLast('/') ?: s(R.string.st_wallpaper_default)
        val options = listOf(s(R.string.st_wallpaper_from_theme), s(R.string.st_wallpaper_own))
        return SettingRow(
            row.id, row.icon, s(row.title), name,
            Control.Dropdown(options, if (own) 1 else 0) { index ->
                if (index == 0) model.setWallpaper(row.display, null) else model.wantWallpaper = row.display
            },
        )
    }

    /** Grid settings rows: discrete paging, rows per page, single row style. */
    fun grid(st: UserSettings): List<SettingRow> = listOf(
        toggleRow(
            SubMeta("discrete", Icons.Rounded.ViewCarousel, R.string.st_discrete_paging, R.string.st_discrete_paging_sub),
            st.discretePaging,
        ) { v -> model.change { it.setDiscretePaging(v) } },
        sliderRow(
            SubMeta("rows", Icons.Rounded.ViewStream, R.string.st_rows, R.string.st_rows_sub),
            SliderSpec(st.gridZoomLevel.toFloat(), ROWS_MIN, ROWS_MAX, ROWS_STEP, "${st.gridZoomLevel}"),
        ) { v -> model.change { it.setGridZoomLevel(v.toInt().toUByte()) } },
        choiceRow(
            SubMeta("rowstyle", Icons.Rounded.ViewAgenda, R.string.st_row_style, R.string.st_row_style_sub),
            listOf(
                SingleRowStyle.STANDARD to R.string.st_row_standard,
                SingleRowStyle.CAROUSEL to R.string.st_row_carousel,
                SingleRowStyle.COVER_FLOW to R.string.st_row_coverflow,
            ),
            st.singleRowStyle,
        ) { v -> model.change { it.setSingleRowStyle(v) } },
    )

    /** App icon style rows: size, hovered size, border radius. */
    fun appIconStyle(st: UserSettings): List<SettingRow> = listOf(
        sliderRow(
            SubMeta("icon_size", Icons.Rounded.PhotoSizeSelectLarge, R.string.st_icon_art_size),
            SliderSpec(st.iconScale, ICON_SCALE_MIN, ICON_SCALE_MAX),
        ) { v -> model.change { it.setIconScale(v) } },
        sliderRow(
            SubMeta("hover_size", Icons.Rounded.ZoomIn, R.string.st_hovered_icon_art_size),
            SliderSpec(st.hoverScale, HOVER_SCALE_MIN, HOVER_SCALE_MAX),
        ) { v -> model.change { it.setHoverScale(v) } },
        sliderRow(
            SubMeta("border_radius", Icons.Rounded.CropFree, R.string.st_border_radius),
            SliderSpec(st.iconRoundness, 0f, ROUNDNESS_MAX),
        ) { v -> model.change { it.setIconRoundness(v) } },
    )

    /** Hero settings rows: display style, gradient overlay, vignette size, logo scales. */
    fun heroSettings(st: UserSettings): List<SettingRow> {
        val styles = listOf(
            HeroDisplayStyle.VIGNETTE to R.string.st_hero_style_vignette,
            HeroDisplayStyle.FULLSCREEN to R.string.st_hero_style_fullscreen,
            HeroDisplayStyle.NONE to R.string.st_hero_style_none,
        )
        val grads = listOf(
            HeroGradientStyle.NONE to R.string.st_hero_grad_none,
            HeroGradientStyle.BLACK_GRADIENT to R.string.st_hero_grad_black,
        )
        return listOf(
            choiceRow(
                SubMeta("hero_style", Icons.Rounded.Image, R.string.st_hero_bg_style),
                styles, st.heroDisplayStyle,
            ) { v -> model.change { it.setHeroDisplayStyle(v) } },
            choiceRow(
                SubMeta("hero_grad", Icons.Rounded.Gradient, R.string.st_hero_gradient),
                grads, st.heroGradientStyle,
            ) { v -> model.change { it.setHeroGradientStyle(v) } },
            sliderRow(
                SubMeta("vignette", Icons.Rounded.AspectRatio, R.string.st_hero_vignette_size),
                SliderSpec(st.heroVignetteSize, 0f, 1f),
            ) { v -> model.change { it.setHeroVignetteSize(v) } },
            sliderRow(
                SubMeta("game_logo", Icons.Rounded.PhotoSizeSelectLarge, R.string.st_hero_logo_size),
                SliderSpec(st.heroLogoScale, LOGO_SCALE_MIN, LOGO_SCALE_MAX),
            ) { v -> model.change { it.setHeroLogoScale(v) } },
            toggleRow(
                SubMeta("hero_hltb", Icons.Rounded.Timer, R.string.st_hero_hltb, R.string.st_hero_hltb_sub),
                st.heroShowHltb,
            ) { v -> model.change { it.setHeroShowHltb(v) } },
            sliderRow(
                SubMeta("folder_logo", Icons.Rounded.PhotoSizeSelectLarge, R.string.st_hero_folder_logo_size),
                SliderSpec(st.heroFolderLogoScale, LOGO_SCALE_MIN, LOGO_SCALE_MAX),
            ) { v -> model.change { it.setHeroFolderLogoScale(v) } },
        ) + heroMotion(st)
    }

    /** How the top screen changes from one element to the next, and how its logo moves while it stays. */
    private fun heroMotion(st: UserSettings): List<SettingRow> = listOf(
        choiceRow(
            SubMeta("hero_transition", Icons.Rounded.Animation, R.string.st_hero_transition, R.string.st_hero_transition_sub),
            listOf(
                HeroTransition.FADE to R.string.st_transition_fade,
                HeroTransition.SLIDE to R.string.st_transition_slide,
                HeroTransition.ZOOM to R.string.st_transition_zoom,
                HeroTransition.NONE to R.string.st_transition_none,
            ),
            st.heroTransition,
        ) { v -> model.change { it.setHeroTransition(v) } },
        choiceRow(
            SubMeta("logo_animation", Icons.Rounded.AutoAwesome, R.string.st_logo_animation, R.string.st_logo_animation_sub),
            listOf(
                LogoAnimation.NONE to R.string.st_logo_still,
                LogoAnimation.FLOAT to R.string.st_logo_float,
                LogoAnimation.BREATHE to R.string.st_logo_breathe,
                LogoAnimation.SWAY to R.string.st_logo_sway,
            ),
            st.logoAnimation,
        ) { v -> model.change { it.setLogoAnimation(v) } },
    )

    /** Dock style rows: icon shape, dock on top, hide dock background. */
    fun dockStyle(st: UserSettings): List<SettingRow> {
        val shapes = listOf(
            DockIconShape.CIRCLE to R.string.st_dock_shape_circle,
            DockIconShape.SQUIRCLE to R.string.st_dock_shape_squircle,
            DockIconShape.ROUNDED_SQUARE to R.string.st_dock_shape_rounded,
            DockIconShape.SQUARE to R.string.st_dock_shape_square,
        )
        return listOf(
            choiceRow(
                SubMeta("dock_shape", Icons.Rounded.CropFree, R.string.st_dock_shape),
                shapes, st.dockIconShape,
            ) { v -> model.change { it.setDockIconShape(v) } },
            toggleRow(
                SubMeta("dock_top", Icons.Rounded.Dock, R.string.st_dock_top, R.string.st_dock_top_sub),
                st.dockOnTop,
            ) { v -> model.change { it.setDockOnTop(v) } },
            toggleRow(
                SubMeta("dock_bg", Icons.Rounded.CropFree, R.string.st_dock_hide_bg, R.string.st_dock_hide_bg_sub),
                st.hideDockBackground,
            ) { v -> model.change { it.setHideDockBackground(v) } },
            sliderRow(
                SubMeta("dock_apps", Icons.Rounded.Apps, R.string.st_dock_apps, R.string.st_dock_apps_sub),
                SliderSpec(st.dockApps.toFloat(), DOCK_APPS_MIN, DOCK_APPS_MAX, 1f, st.dockApps.toString()),
            ) { v -> model.change(refreshHome = true) { it.setDockApps(v.roundToInt().toUByte()) } },
            toggleRow(
                SubMeta("dock_hide", Icons.Rounded.VerticalAlignTop, R.string.st_dock_auto_hide, R.string.st_dock_auto_hide_sub),
                st.dockAutoHide,
            ) { v -> model.change { it.setDockAutoHide(v) } },
        )
    }

    /** Sound settings rows: SFX toggle, volume, and sound pack. */
    fun soundSettings(st: UserSettings): List<SettingRow> = listOf(
        toggleRow(
            SubMeta("sfx", Icons.AutoMirrored.Rounded.VolumeUp, R.string.st_sfx, R.string.st_sfx_sub),
            st.sfxEnabled,
        ) { v -> model.change { it.setSfxEnabled(v) } },
        sliderRow(
            SubMeta("sfx_vol", Icons.Rounded.GraphicEq, R.string.st_sfx_volume),
            SliderSpec(st.sfxVolume, 0f, 1f),
        ) { v -> model.change { it.setSfxVolume(v) } },
        SettingRow(
            "sound_pack", Icons.Rounded.Layers, s(R.string.st_pack_sounds),
            s(R.string.st_packs_sub), Control.Chevron, onActivate = {
                model.push(Page.Packs(AssetCategory.SOUNDS))
            },
        ),
    )

    /** Jingles and music settings rows: music mode, music volume, jingle volume. */
    fun jinglesSettings(st: UserSettings): List<SettingRow> {
        val modes = listOf(
            MusicMode.DISABLED to R.string.st_music_disabled,
            MusicMode.PLAYLIST to R.string.st_music_playlist,
            MusicMode.TIME to R.string.st_music_time_based,
        )
        return listOf(
            choiceRow(
                SubMeta("music_mode", Icons.Rounded.MusicNote, R.string.st_bg_music_mode),
                modes, st.musicMode,
            ) { v -> model.change { it.setMusicMode(v) } },
            sliderRow(
                SubMeta("music_vol", Icons.Rounded.GraphicEq, R.string.st_music_volume),
                SliderSpec(st.musicVolume, 0f, 1f),
            ) { v -> model.change { it.setMusicVolume(v) } },
            sliderRow(
                SubMeta("jingle_vol", Icons.AutoMirrored.Rounded.VolumeUp, R.string.st_jingle_volume),
                SliderSpec(st.jingleVolume, 0f, 1f),
            ) { v -> model.change { it.setJingleVolume(v) } },
        )
    }

    /** Animation settings rows: UI animation speed. */
    fun animation(st: UserSettings): List<SettingRow> {
        val speeds = listOf(
            AnimationSpeed.NORMAL to R.string.st_anim_normal,
            AnimationSpeed.FAST to R.string.st_anim_fast,
            AnimationSpeed.OFF to R.string.st_anim_off,
        )
        return listOf(
            choiceRow(
                SubMeta(
                    "anim_speed", Icons.Rounded.Speed, R.string.st_animation_speed,
                    R.string.st_animation_style_sub,
                ),
                speeds, st.animationSpeed,
            ) { v -> model.change { it.setAnimationSpeed(v) } },
        )
    }

    /** Now playing rows: idle screen darkening, idle color saturation. */
    fun nowPlaying(st: UserSettings): List<SettingRow> = listOf(
        sliderRow(
            SubMeta("np_dim", Icons.Rounded.Animation, R.string.st_now_playing_dimming),
            SliderSpec(st.nowPlayingDimming, 0f, 1f),
        ) { v -> model.change { it.setNowPlayingDimming(v) } },
        sliderRow(
            SubMeta("np_sat", Icons.Rounded.Opacity, R.string.st_now_playing_saturation),
            SliderSpec(st.nowPlayingSaturation, 0f, 1f),
        ) { v -> model.change { it.setNowPlayingSaturation(v) } },
        sliderRow(
            SubMeta("np_idle", Icons.Rounded.Timer, R.string.st_now_playing_idle, R.string.st_now_playing_idle_sub),
            SliderSpec(
                st.nowPlayingIdleSeconds.toFloat(), MIN_IDLE_SECONDS, MAX_IDLE_SECONDS, IDLE_STEP_SECONDS,
                s(R.string.st_seconds, st.nowPlayingIdleSeconds.toInt()),
            ),
        ) { v -> model.change { it.setNowPlayingIdleSeconds(v.toInt().toUShort()) } },
    )
}
