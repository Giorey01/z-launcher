package dev.zlauncher

import dev.zlauncher.core.nativecore.AccountCheck
import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.FillField
import dev.zlauncher.core.nativecore.MetaMode
import dev.zlauncher.core.nativecore.MetaSource
import dev.zlauncher.core.nativecore.MetaTrigger
import dev.zlauncher.core.nativecore.ScrapeListener
import dev.zlauncher.core.nativecore.SourceStatus
import dev.zlauncher.ui.settings.toMessage
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The metadata choices and the orchestrator run, through the real Rust library (RF-18, RF-19). */
class MetadataCoreTest {
    /** A listener that never cancels and records the sources it was told about. */
    private class Quiet : ScrapeListener {
        /** The sources announced, in order. */
        val sources = mutableListOf<MetaSource>()

        override fun onGame(done: UInt, total: UInt) = Unit

        override fun isCancelled(): Boolean = false

        override fun onSource(source: MetaSource) {
            sources += source
        }
    }

    /** An empty core in a temporary folder. */
    private fun core(): Core = Core(Files.createTempDirectory("zl-meta-test").resolve("data").toString())

    /** The defaults: five sources in order, none off, only missing, Wi-Fi only; a saved choice reads back. */
    @Test
    fun configHasDefaultsAndRoundTrips() {
        val core = core()
        val config = core.metadataConfig()
        assertEquals(7, config.sourcesOrder.size)
        assertEquals(MetaSource.SWITCH, config.sourcesOrder.last())
        assertEquals(MetaSource.ESDE, config.sourcesOrder.first())
        assertTrue(config.disabledSources.isEmpty())
        assertEquals(MetaMode.MISSING_ONLY, config.mode)
        assertTrue(config.wifiOnly)

        val saved = config.copy(
            sourcesOrder = config.sourcesOrder.reversed(),
            disabledSources = listOf(MetaSource.STEAM_STORE),
            mode = MetaMode.CHOSEN_FIELDS,
            chosenFields = listOf(FillField.DESCRIPTION, FillField.COVER),
            wifiOnly = false,
        )
        core.setMetadataConfig(saved)
        assertEquals(saved, core.metadataConfig())
    }

    /** On a metered line the sources that need the internet are reported as waiting, and the line says how many. */
    @Test
    fun meteredRunLeavesNetworkSourcesOut() {
        val core = core()
        val listener = Quiet()
        val report = core.runMetadata(MetaTrigger.Manual(null, null), false, listener)
        val waiting = report.sources.filter { it.status == SourceStatus.METERED }.map { it.source }
        assertEquals(
            setOf(MetaSource.STEAM_GRID_DB, MetaSource.STEAM_STORE, MetaSource.LIBRETRO_DB, MetaSource.HLTB, MetaSource.SCREEN_SCRAPER, MetaSource.SWITCH),
            waiting.toSet(),
        )
        assertEquals(listOf(MetaSource.ESDE), listener.sources)
        assertEquals(R.string.msg_meta_metered, report.toMessage().res)
        assertFalse(report.sources.any { it.filled > 0u })
    }

    /** A game HowLongToBeat gave nothing for has no times: the sheet shows no row. */
    @Test
    fun unknownGameHasNoHltbTimes() {
        assertNull(core().gameHltb(1L))
    }

    /** ScreenScraper without the build's developer credentials is unavailable and a run reports it without asking. */
    @Test
    fun screenScraperIsUnavailableWithoutDeveloperCredentials() {
        val core = core()
        assertFalse(core.screenscraperState().available)
        assertFalse(core.setScreenscraperDeveloper("", "", "ZLauncher"))
        assertEquals(AccountCheck.UNAVAILABLE, core.checkScreenscraperAccount("someone", "secret"))
        val config = core.metadataConfig()
        core.setMetadataConfig(config.copy(disabledSources = config.sourcesOrder.filter { it != MetaSource.SCREEN_SCRAPER }))
        val report = core.runMetadata(MetaTrigger.Manual(null, null), true, Quiet())
        assertEquals(listOf(SourceStatus.UNAVAILABLE), report.sources.map { it.status })
    }

    /** The account is stored through the core, only its name comes back, and a bad value is refused. */
    @Test
    fun screenScraperAccountRoundTrips() {
        val core = core()
        assertTrue(core.setScreenscraperDeveloper("dev", "devpw", "ZLauncher"))
        assertTrue(core.screenscraperState().available)
        core.setScreenscraperAccount("retro", "secret")
        assertEquals("retro", core.screenscraperState().user)
        assertTrue(runCatching { core.setScreenscraperAccount("   ", "x") }.isFailure)
        core.setScreenscraperAccount(null, null)
        assertEquals(null, core.screenscraperState().user)
    }
}
