package io.github.maya69.muxy

import android.content.Context
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.unit.dp

data class MuxyPalette(
    val id: String,
    val name: String,
    val tagline: String,
    val bg: Color,
    val navBg: Color,
    val surface: Color,
    val card: Color,
    val text: Color,
    val muted: Color,
    val accent: Color,
    val accentInk: Color,
    val online: Color = Color(0xFF4ADE80),
    val offline: Color = Color(0xFF6B7280),
    val danger: Color = Color(0xFFFCA5A5)
)

val MUXY_THEMES = listOf(
    MuxyPalette(
        id = "obsidian-ice",
        name = "Obsidian Ice",
        tagline = "Default · Pure dark minimal",
        bg = Color(0xFF0D1014),
        navBg = Color(0xFF0A0D11),
        surface = Color(0xFF161B22),
        card = Color(0xFF1F2731),
        text = Color(0xFFE6EDF3),
        muted = Color(0xFF8D98A5),
        accent = Color(0xFFE6EDF3),
        accentInk = Color(0xFF0D1014)
    ),
    MuxyPalette(
        id = "noir-cream",
        name = "Noir Cream",
        tagline = "Pitch black OLED & vintage cream",
        bg = Color(0xFF000000),
        navBg = Color(0xFF050505),
        surface = Color(0xFF0E0E0D),
        card = Color(0xFF161614),
        text = Color(0xFFF1EDE1),
        muted = Color(0xFF9A9587),
        accent = Color(0xFFF1EDE1),
        accentInk = Color(0xFF000000),
        offline = Color(0xFF6B6860)
    ),
    MuxyPalette(
        id = "midnight-indigo",
        name = "Midnight Indigo",
        tagline = "Mockup · Deep night & violet",
        bg = Color(0xFF0E0C1D),
        navBg = Color(0xFF0B0917),
        surface = Color(0xFF17142C),
        card = Color(0xFF211D3B),
        text = Color(0xFFF4F2FF),
        muted = Color(0xFF9C96BE),
        accent = Color(0xFF7B61FF),
        accentInk = Color(0xFFFFFFFF)
    ),
    MuxyPalette(
        id = "midnight-gold",
        name = "Midnight Gold",
        tagline = "Desktop · Slate & amber",
        bg = Color(0xFF11161C),
        navBg = Color(0xFF0E1318),
        surface = Color(0xFF181F27),
        card = Color(0xFF202933),
        text = Color(0xFFF1F5F9),
        muted = Color(0xFF8F9CAB),
        accent = Color(0xFFF5C451),
        accentInk = Color(0xFF11161C)
    ),
    MuxyPalette(
        id = "nordic-teal",
        name = "Nordic Teal",
        tagline = "Fjord night & seafoam",
        bg = Color(0xFF0E1518),
        navBg = Color(0xFF0B1114),
        surface = Color(0xFF162126),
        card = Color(0xFF1F2E35),
        text = Color(0xFFECF8F7),
        muted = Color(0xFF8AA4AA),
        accent = Color(0xFF2DD4BF),
        accentInk = Color(0xFF0E1518)
    ),
    MuxyPalette(
        id = "cinema-ember",
        name = "Cinema Ember",
        tagline = "Warm espresso & coral",
        bg = Color(0xFF121010),
        navBg = Color(0xFF0E0C0C),
        surface = Color(0xFF1C1817),
        card = Color(0xFF27211F),
        text = Color(0xFFF8F2EE),
        muted = Color(0xFFA89991),
        accent = Color(0xFFFF8C42),
        accentInk = Color(0xFF121010)
    ),
    MuxyPalette(
        id = "aurora-violet",
        name = "Aurora Violet",
        tagline = "Anime indigo & soft iris",
        bg = Color(0xFF0F101A),
        navBg = Color(0xFF0C0D15),
        surface = Color(0xFF171928),
        card = Color(0xFF22253A),
        text = Color(0xFFF0F1FF),
        muted = Color(0xFF9296B6),
        accent = Color(0xFFA78BFA),
        accentInk = Color(0xFF0F101A)
    )
)

val LocalMuxyPalette = compositionLocalOf { MUXY_THEMES.first() }

object MuxyUiPrefs {
    private const val PREF_NAME = "muxy_ui_prefs"
    private const val KEY_THEME = "theme_id"
    private const val KEY_ANIMS = "animations_enabled"

    fun loadThemeId(context: Context): String =
        context.getSharedPreferences(PREF_NAME, Context.MODE_PRIVATE)
            .getString(KEY_THEME, MUXY_THEMES.first().id) ?: MUXY_THEMES.first().id

    fun saveThemeId(context: Context, id: String) {
        context.getSharedPreferences(PREF_NAME, Context.MODE_PRIVATE)
            .edit().putString(KEY_THEME, id).apply()
    }

    fun loadAnimationsEnabled(context: Context): Boolean =
        context.getSharedPreferences(PREF_NAME, Context.MODE_PRIVATE)
            .getBoolean(KEY_ANIMS, true)

    fun saveAnimationsEnabled(context: Context, enabled: Boolean) {
        context.getSharedPreferences(PREF_NAME, Context.MODE_PRIVATE)
            .edit().putBoolean(KEY_ANIMS, enabled).apply()
    }

    fun paletteById(id: String): MuxyPalette =
        MUXY_THEMES.firstOrNull { it.id == id } ?: MUXY_THEMES.first()
}

/**
 * Crisp, zero-dependency 24dp Material-style stroke icons (no heavy material-icons-extended APK bloat).
 */
object MuxyIcons {
    private fun strokeIcon(name: String, block: ImageVector.Builder.() -> Unit): ImageVector =
        ImageVector.Builder(
            name = name,
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f
        ).apply(block).build()

    val Home: ImageVector by lazy {
        strokeIcon("Home") {
            path(stroke = SolidColor(Color.White), strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(3f, 10.5f); lineTo(12f, 3f); lineTo(21f, 10.5f)
                moveTo(5f, 9.5f); lineTo(5f, 20f); lineTo(19f, 20f); lineTo(19f, 9.5f)
            }
        }
    }

    val Library: ImageVector by lazy {
        strokeIcon("Library") {
            path(stroke = SolidColor(Color.White), strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(4f, 5f); lineTo(10f, 5f); lineTo(10f, 11f); lineTo(4f, 11f); close()
                moveTo(14f, 5f); lineTo(20f, 5f); lineTo(20f, 11f); lineTo(14f, 11f); close()
                moveTo(4f, 15f); lineTo(10f, 15f); lineTo(10f, 21f); lineTo(4f, 21f); close()
                moveTo(14f, 15f); lineTo(20f, 15f); lineTo(20f, 21f); lineTo(14f, 21f); close()
            }
        }
    }

    val Transfers: ImageVector by lazy {
        strokeIcon("Transfers") {
            path(stroke = SolidColor(Color.White), strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12f, 3f); lineTo(12f, 15f)
                moveTo(7f, 10f); lineTo(12f, 15f); lineTo(17f, 10f)
                moveTo(4f, 19f); lineTo(20f, 19f)
            }
        }
    }

    val Folder: ImageVector by lazy {
        strokeIcon("Folder") {
            path(stroke = SolidColor(Color.White), strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(3f, 7f); lineTo(9f, 7f); lineTo(11f, 9f); lineTo(21f, 9f); lineTo(21f, 19f); lineTo(3f, 19f); close()
            }
        }
    }

    val Devices: ImageVector by lazy {
        strokeIcon("Devices") {
            path(stroke = SolidColor(Color.White), strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(3f, 5f); lineTo(17f, 5f); lineTo(17f, 15f); lineTo(3f, 15f); close()
                moveTo(1f, 18f); lineTo(14f, 18f)
                moveTo(17f, 10f); lineTo(21f, 10f); lineTo(21f, 20f); lineTo(16f, 20f); lineTo(16f, 10f)
            }
        }
    }

    val Settings: ImageVector by lazy {
        strokeIcon("Settings") {
            path(stroke = SolidColor(Color.White), strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12f, 9f); arcTo(3f, 3f, 0f, true, true, 12f, 15f); arcTo(3f, 3f, 0f, true, true, 12f, 9f)
                moveTo(12f, 2f); lineTo(12f, 4.5f)
                moveTo(12f, 19.5f); lineTo(12f, 22f)
                moveTo(4.9f, 4.9f); lineTo(6.7f, 6.7f)
                moveTo(17.3f, 17.3f); lineTo(19.1f, 19.1f)
                moveTo(2f, 12f); lineTo(4.5f, 12f)
                moveTo(19.5f, 12f); lineTo(22f, 12f)
                moveTo(4.9f, 19.1f); lineTo(6.7f, 17.3f)
                moveTo(17.3f, 6.7f); lineTo(19.1f, 4.9f)
            }
        }
    }

    val Bell: ImageVector by lazy {
        strokeIcon("Bell") {
            path(stroke = SolidColor(Color.White), strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(6f, 16f); lineTo(6f, 10f); curveTo(6f, 6.7f, 8.7f, 4f, 12f, 4f); curveTo(15.3f, 4f, 18f, 6.7f, 18f, 10f); lineTo(18f, 16f); lineTo(20f, 18f); lineTo(4f, 18f); close()
                moveTo(10f, 20f); curveTo(10f, 21.1f, 10.9f, 22f, 12f, 22f); curveTo(13.1f, 22f, 14f, 21.1f, 14f, 20f)
            }
        }
    }

    val Back: ImageVector by lazy {
        strokeIcon("Back") {
            path(stroke = SolidColor(Color.White), strokeLineWidth = 2.2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(15f, 5f); lineTo(8f, 12f); lineTo(15f, 19f)
            }
        }
    }

    val Plus: ImageVector by lazy {
        strokeIcon("Plus") {
            path(stroke = SolidColor(Color.White), strokeLineWidth = 2.2f, strokeLineCap = StrokeCap.Round) {
                moveTo(12f, 5f); lineTo(12f, 19f)
                moveTo(5f, 12f); lineTo(19f, 12f)
            }
        }
    }

    val Play: ImageVector by lazy {
        strokeIcon("Play") {
            path(fill = SolidColor(Color.White)) {
                moveTo(7f, 5f); lineTo(19f, 12f); lineTo(7f, 19f); close()
            }
        }
    }

    val Star: ImageVector by lazy {
        strokeIcon("Star") {
            path(fill = SolidColor(Color.White)) {
                moveTo(12f, 2.5f); lineTo(14.9f, 8.6f); lineTo(21.6f, 9.5f); lineTo(16.8f, 14.1f); lineTo(17.9f, 20.8f); lineTo(12f, 17.6f); lineTo(6.1f, 20.8f); lineTo(7.2f, 14.1f); lineTo(2.4f, 9.5f); lineTo(9.1f, 8.6f); close()
            }
        }
    }

    val Refresh: ImageVector by lazy {
        strokeIcon("Refresh") {
            path(stroke = SolidColor(Color.White), strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(20f, 12f); curveTo(20f, 16.4f, 16.4f, 20f, 12f, 20f); curveTo(7.6f, 20f, 4f, 16.4f, 4f, 12f); curveTo(4f, 7.6f, 7.6f, 4f, 12f, 4f); curveTo(15f, 4f, 17.6f, 5.6f, 19f, 8f)
                moveTo(19f, 3.5f); lineTo(19f, 8f); lineTo(14.5f, 8f)
            }
        }
    }

    val Search: ImageVector by lazy {
        strokeIcon("Search") {
            path(stroke = SolidColor(Color.White), strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round) {
                moveTo(11f, 4f); arcTo(7f, 7f, 0f, true, true, 11f, 18f); arcTo(7f, 7f, 0f, true, true, 11f, 4f)
                moveTo(20f, 20f); lineTo(16.2f, 16.2f)
            }
        }
    }

    val Check: ImageVector by lazy {
        strokeIcon("Check") {
            path(stroke = SolidColor(Color.White), strokeLineWidth = 2.4f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(5f, 12.5f); lineTo(9.5f, 17f); lineTo(19f, 7f)
            }
        }
    }

    val Qr: ImageVector by lazy {
        strokeIcon("Qr") {
            path(stroke = SolidColor(Color.White), strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(4f, 4f); lineTo(10f, 4f); lineTo(10f, 10f); lineTo(4f, 10f); close()
                moveTo(14f, 4f); lineTo(20f, 4f); lineTo(20f, 10f); lineTo(14f, 10f); close()
                moveTo(4f, 14f); lineTo(10f, 14f); lineTo(10f, 20f); lineTo(4f, 20f); close()
                moveTo(14f, 14f); lineTo(17f, 14f); moveTo(20f, 14f); lineTo(20f, 20f); moveTo(14f, 20f); lineTo(17f, 20f)
            }
        }
    }

    val Trash: ImageVector by lazy {
        strokeIcon("Trash") {
            path(stroke = SolidColor(Color.White), strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(4f, 7f); lineTo(20f, 7f)
                moveTo(9f, 7f); lineTo(9f, 4f); lineTo(15f, 4f); lineTo(15f, 7f)
                moveTo(6f, 7f); lineTo(7f, 20f); lineTo(17f, 20f); lineTo(18f, 7f)
            }
        }
    }
}
