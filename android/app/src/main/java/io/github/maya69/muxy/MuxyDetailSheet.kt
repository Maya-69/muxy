package io.github.maya69.muxy

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

private val EP_SE_RX = Regex("\\bS\\d{1,2}E(\\d{1,4})\\b", RegexOption.IGNORE_CASE)
private val EP_WORD_RX = Regex("\\b(?:ep|episode)\\s*\\.?\\s*(\\d{1,4})\\b", RegexOption.IGNORE_CASE)
private val EP_DASH_RX = Regex("\\s-\\s(\\d{1,4})(?:v\\d+)?(?:\\s|\\(|\\[|\\.|$)")
private val EP_TITLE_RX = Regex("\\b(?:ep|episode)\\s*\\.?\\s*\\d{1,4}\\s*[-–:]\\s*(.+)$", RegexOption.IGNORE_CASE)

internal fun normalizeAndroidShowKey(raw: String): String {
    var s = raw.lowercase()
    s = s.replace(Regex("\\s*-\\s*(?:ep|episode)\\s*\\.?\\s*\\d+.*$"), "")
    s = s.replace(Regex("\\s*s\\d{1,2}(?:e\\d{1,4})?.*$"), "")
    s = s.replace(Regex("\\s*-\\s*\\d{1,4}.*$"), "")
    s = s.replace(Regex("[._\\-:!?'\",()\\[\\]]+"), " ")
    return s.replace(Regex("\\s+"), " ").trim()
}

internal fun extractAndroidEpisodeNumber(entry: CatalogEntry, fallbackIndex: Int? = null): Int? {
    entry.item.episode?.let { if (it >= 0) return it }
    val file = entry.item.relativePath.substringAfterLast('/').substringAfterLast('\\')
    EP_SE_RX.find(file)?.groupValues?.get(1)?.toIntOrNull()?.let { return it }
    EP_WORD_RX.find(file)?.groupValues?.get(1)?.toIntOrNull()?.let { return it }
    EP_DASH_RX.find(file)?.groupValues?.get(1)?.toIntOrNull()?.let { return it }
    EP_WORD_RX.find(entry.item.title)?.groupValues?.get(1)?.toIntOrNull()?.let { return it }
    return fallbackIndex?.plus(1)
}

internal fun extractAndroidEpisodeTitle(entry: CatalogEntry, fallbackNum: Int?): String {
    val file = entry.item.relativePath.substringAfterLast('/').substringAfterLast('\\').substringBeforeLast('.')
    EP_TITLE_RX.find(file)?.groupValues?.get(1)?.trim()?.takeIf { it.isNotEmpty() }?.let { return it }
    EP_TITLE_RX.find(entry.item.title)?.groupValues?.get(1)?.trim()?.takeIf { it.isNotEmpty() }?.let { return it }
    return if (fallbackNum != null) "Episode $fallbackNum" else entry.item.title
}

/**
 * Full-bleed native Android Detail screen (inspired by reference #9 & mobile detail mockups).
 * Fixed episode number pills (no "•" dots!), range tabs for long shows, instant switching.
 */
@Composable
fun MuxyDetailScreen(
    entry: CatalogEntry,
    relatedEpisodes: List<CatalogEntry>,
    onBack: () -> Unit,
    onPlay: (CatalogEntry) -> Unit,
    onDownload: (CatalogEntry) -> Unit
) {
    val p = LocalMuxyPalette.current
    var activeEntry by remember(entry.item.id) { mutableStateOf(entry) }
    var activeTab by remember { mutableStateOf(if (relatedEpisodes.size > 1) "Episodes" else "Details") }
    var expandBio by remember { mutableStateOf(false) }
    val pageSize = 20
    var selectedRange by remember(entry.item.id) {
        val idx = relatedEpisodes.indexOfFirst { it.item.id == entry.item.id }.coerceAtLeast(0)
        mutableIntStateOf(idx / pageSize)
    }

    val heroArt = activeEntry.item.backdropUrl ?: activeEntry.item.posterUrl ?: activeEntry.item.thumbnailUrl
    val resumeReady = activeEntry.progress != null &&
        !activeEntry.progress!!.watched &&
        activeEntry.progress!!.positionMs > 5000L
    val totalPages = ((relatedEpisodes.size + pageSize - 1) / pageSize).coerceAtLeast(1)
    val safePage = selectedRange.coerceIn(0, totalPages - 1)
    val pageStart = safePage * pageSize
    val visibleEpisodes = relatedEpisodes.subList(
        pageStart,
        (pageStart + pageSize).coerceAtMost(relatedEpisodes.size)
    )

    val cleanShowTitle = remember(activeEntry.item.title, relatedEpisodes.size) {
        if (relatedEpisodes.size > 1) {
            activeEntry.item.title.substringBefore(" - Episode").substringBefore(" - Ep").trim()
        } else {
            activeEntry.item.title
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(p.bg)
    ) {
        LazyColumn(
            modifier = Modifier
                .fillMaxSize()
                .navigationBarsPadding(),
            contentPadding = PaddingValues(bottom = 32.dp)
        ) {
            // Full-bleed Hero Artwork fading seamlessly into bg
            item {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(380.dp)
                ) {
                    if (!heroArt.isNullOrBlank()) {
                        MuxyArtworkImage(
                            url = heroArt,
                            contentDescription = cleanShowTitle,
                            modifier = if (activeEntry.online) Modifier.fillMaxSize()
                            else Modifier.fillMaxSize().alpha(0.45f).blur(10.dp)
                        )
                    } else {
                        Box(
                            modifier = Modifier
                                .fillMaxSize()
                                .background(Brush.verticalGradient(listOf(p.card, p.surface, p.bg)))
                        )
                    }

                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .background(
                                Brush.verticalGradient(
                                    0.0f to Color.Black.copy(alpha = 0.35f),
                                    0.38f to Color.Transparent,
                                    0.72f to p.bg.copy(alpha = 0.78f),
                                    1.0f to p.bg
                                )
                            )
                    )

                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .statusBarsPadding()
                            .padding(horizontal = 16.dp, vertical = 12.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Box(
                            modifier = Modifier
                                .size(40.dp)
                                .clip(CircleShape)
                                .background(Color.Black.copy(alpha = 0.45f))
                                .border(1.dp, Color.White.copy(alpha = 0.16f), CircleShape)
                                .clickable(onClick = onBack),
                            contentAlignment = Alignment.Center
                        ) {
                            Icon(
                                imageVector = MuxyIcons.Back,
                                contentDescription = "Back",
                                tint = Color.White,
                                modifier = Modifier.size(20.dp)
                            )
                        }

                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            modifier = Modifier
                                .clip(CircleShape)
                                .background(Color.Black.copy(alpha = 0.48f))
                                .border(1.dp, Color.White.copy(alpha = 0.14f), CircleShape)
                                .padding(horizontal = 12.dp, vertical = 6.dp)
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(7.dp)
                                    .clip(CircleShape)
                                    .background(if (activeEntry.online) p.online else p.offline)
                            )
                            Text(
                                text = if (activeEntry.online) activeEntry.deviceName else "Offline · ${activeEntry.deviceName}",
                                color = Color.White,
                                fontSize = 11.sp,
                                fontWeight = FontWeight.Medium
                            )
                        }
                    }

                    Column(
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .fillMaxWidth()
                            .padding(horizontal = 20.dp),
                        horizontalAlignment = Alignment.CenterHorizontally
                    ) {
                        Text(
                            text = cleanShowTitle,
                            color = p.text,
                            fontSize = 25.sp,
                            fontWeight = FontWeight.ExtraBold,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis
                        )
                        Spacer(modifier = Modifier.height(6.dp))
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            activeEntry.item.year?.let {
                                Text("$it", color = p.muted, fontSize = 12.sp)
                            }
                            activeEntry.item.rating?.let { r ->
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(3.dp)
                                ) {
                                    Icon(
                                        imageVector = MuxyIcons.Star,
                                        contentDescription = null,
                                        tint = Color(0xFFF5C451),
                                        modifier = Modifier.size(13.dp)
                                    )
                                    Text(
                                        "%.1f".format(r),
                                        color = p.text,
                                        fontSize = 12.sp,
                                        fontWeight = FontWeight.SemiBold
                                    )
                                }
                            }
                            if (relatedEpisodes.size > 1) {
                                Text("${relatedEpisodes.size} eps", color = p.muted, fontSize = 12.sp)
                            }
                            Text(
                                MuxyTitleCleaner.formatBytes(activeEntry.item.sizeBytes),
                                color = p.muted,
                                fontSize = 12.sp
                            )
                        }
                    }
                }
            }

            // Overview + Prominent Play Now CTA
            item {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 20.dp, vertical = 14.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp)
                ) {
                    activeEntry.item.overview?.takeIf { it.isNotBlank() }?.let { ov ->
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Text(
                                text = ov,
                                color = p.muted,
                                fontSize = 13.sp,
                                lineHeight = 19.sp,
                                maxLines = if (expandBio) 12 else 3,
                                overflow = TextOverflow.Ellipsis
                            )
                            if (ov.length > 160) {
                                Text(
                                    text = if (expandBio) "Show less" else "Show more",
                                    color = p.accent,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    modifier = Modifier.clickable { expandBio = !expandBio }
                                )
                            }
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Button(
                            onClick = { onPlay(activeEntry) },
                            enabled = activeEntry.online,
                            shape = CircleShape,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = p.accent,
                                contentColor = p.accentInk,
                                disabledContainerColor = p.card,
                                disabledContentColor = p.muted
                            ),
                            modifier = Modifier
                                .weight(1f)
                                .height(52.dp)
                        ) {
                            Icon(
                                imageVector = MuxyIcons.Play,
                                contentDescription = null,
                                modifier = Modifier.size(18.dp)
                            )
                            Spacer(modifier = Modifier.width(8.dp))
                            val epLabel = if (relatedEpisodes.size > 1) {
                                val n = extractAndroidEpisodeNumber(activeEntry)
                                if (n != null) " Ep $n" else ""
                            } else ""
                            Text(
                                text = when {
                                    !activeEntry.online -> "Device Offline"
                                    resumeReady -> "Resume$epLabel · ${MuxyStreamHelpers.formatDuration(activeEntry.progress!!.positionMs)}"
                                    else -> "Play Now$epLabel"
                                },
                                fontSize = 15.sp,
                                fontWeight = FontWeight.Bold
                            )
                        }

                        if (!activeEntry.isLocal && activeEntry.online) {
                            Box(
                                modifier = Modifier
                                    .size(52.dp)
                                    .clip(CircleShape)
                                    .background(p.card)
                                    .border(1.dp, Color.White.copy(alpha = 0.12f), CircleShape)
                                    .clickable { onDownload(activeEntry) },
                                contentAlignment = Alignment.Center
                            ) {
                                Icon(
                                    imageVector = MuxyIcons.Transfers,
                                    contentDescription = "Download",
                                    tint = p.text,
                                    modifier = Modifier.size(20.dp)
                                )
                            }
                        }
                    }

                    // Pill Tabs
                    val tabs = buildList {
                        if (relatedEpisodes.size > 1) add("Episodes")
                        add("Details")
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        tabs.forEach { t ->
                            val selected = activeTab == t
                            Text(
                                text = t,
                                color = if (selected) p.bg else p.muted,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.SemiBold,
                                modifier = Modifier
                                    .clip(CircleShape)
                                    .background(if (selected) p.text else p.surface)
                                    .clickable { activeTab = t }
                                    .padding(horizontal = 16.dp, vertical = 8.dp)
                            )
                        }
                    }
                }
            }

            if (activeTab == "Episodes" && relatedEpisodes.size > 1) {
                item {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        if (totalPages > 1) {
                            LazyRow(
                                contentPadding = PaddingValues(horizontal = 20.dp),
                                horizontalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                items(totalPages) { page ->
                                    val start = page * pageSize + 1
                                    val end = ((page + 1) * pageSize).coerceAtMost(relatedEpisodes.size)
                                    val sel = page == safePage
                                    Text(
                                        text = "$start–$end",
                                        color = if (sel) p.accentInk else p.muted,
                                        fontSize = 11.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        modifier = Modifier
                                            .clip(CircleShape)
                                            .background(if (sel) p.accent else p.surface)
                                            .clickable { selectedRange = page }
                                            .padding(horizontal = 12.dp, vertical = 6.dp)
                                    )
                                }
                            }
                        }

                        // Crisp Numbered Episode Pills (Fixed: NEVER shows "•" dots!)
                        LazyRow(
                            contentPadding = PaddingValues(horizontal = 20.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            itemsIndexed(visibleEpisodes, key = { _, ep -> ep.item.id }) { localIdx, ep ->
                                val isCur = ep.item.id == activeEntry.item.id
                                val epNum = extractAndroidEpisodeNumber(ep, pageStart + localIdx) ?: (pageStart + localIdx + 1)
                                val label = "%02d".format(epNum)
                                Box(
                                    modifier = Modifier
                                        .height(40.dp)
                                        .widthIn(min = 48.dp)
                                        .clip(RoundedCornerShape(12.dp))
                                        .background(if (isCur) p.accent else p.surface)
                                        .border(
                                            width = if (isCur) 0.dp else 1.dp,
                                            color = if (isCur) Color.Transparent else Color.White.copy(alpha = 0.08f),
                                            shape = RoundedCornerShape(12.dp)
                                        )
                                        .clickable { activeEntry = ep }
                                        .padding(horizontal = 12.dp),
                                    contentAlignment = Alignment.Center
                                ) {
                                    Text(
                                        text = label,
                                        color = if (isCur) p.accentInk else p.text,
                                        fontSize = 13.sp,
                                        fontWeight = FontWeight.Bold,
                                        softWrap = false,
                                        maxLines = 1
                                    )
                                }
                            }
                        }

                        Text(
                            text = "Episodes",
                            color = p.text,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.padding(horizontal = 20.dp, vertical = 4.dp)
                        )
                    }
                }

                itemsIndexed(visibleEpisodes, key = { _, ep -> "card-${ep.item.id}" }) { localIdx, ep ->
                    val epNum = extractAndroidEpisodeNumber(ep, pageStart + localIdx)
                    val epTitle = extractAndroidEpisodeTitle(ep, epNum)
                    val thumb = ep.item.thumbnailUrl ?: ep.item.backdropUrl ?: ep.item.posterUrl
                    val prog = ep.progress
                    val isCur = ep.item.id == activeEntry.item.id

                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 20.dp, vertical = 5.dp)
                            .clip(RoundedCornerShape(16.dp))
                            .background(if (isCur) p.card else p.surface)
                            .border(
                                width = if (isCur) 1.dp else 0.dp,
                                color = if (isCur) p.accent.copy(alpha = 0.5f) else Color.Transparent,
                                shape = RoundedCornerShape(16.dp)
                            )
                            .clickable {
                                activeEntry = ep
                                if (ep.online) onPlay(ep)
                            }
                            .padding(10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        Box(
                            modifier = Modifier
                                .size(width = 112.dp, height = 66.dp)
                                .clip(RoundedCornerShape(10.dp))
                                .background(p.bg),
                            contentAlignment = Alignment.Center
                        ) {
                            if (!thumb.isNullOrBlank()) {
                                MuxyArtworkImage(
                                    url = thumb,
                                    contentDescription = epTitle,
                                    modifier = if (ep.online) Modifier.fillMaxSize()
                                    else Modifier.fillMaxSize().alpha(0.4f).blur(5.dp)
                                )
                            }
                            Box(
                                modifier = Modifier
                                    .align(Alignment.TopStart)
                                    .padding(5.dp)
                                    .clip(RoundedCornerShape(5.dp))
                                    .background(Color.Black.copy(alpha = 0.78f))
                                    .padding(horizontal = 5.dp, vertical = 2.dp)
                            ) {
                                Text(
                                    text = "EP ${epNum ?: "?"}",
                                    color = Color.White,
                                    fontSize = 9.sp,
                                    fontWeight = FontWeight.Bold
                                )
                            }
                            if (prog != null && prog.watched) {
                                Box(
                                    modifier = Modifier
                                        .align(Alignment.TopEnd)
                                        .padding(5.dp)
                                        .size(16.dp)
                                        .clip(CircleShape)
                                        .background(p.online),
                                    contentAlignment = Alignment.Center
                                ) {
                                    Icon(MuxyIcons.Check, contentDescription = "Watched", tint = p.bg, modifier = Modifier.size(10.dp))
                                }
                            } else {
                                Box(
                                    modifier = Modifier
                                        .size(26.dp)
                                        .clip(CircleShape)
                                        .background(Color.White.copy(alpha = 0.85f)),
                                    contentAlignment = Alignment.Center
                                ) {
                                    Icon(
                                        imageVector = MuxyIcons.Play,
                                        contentDescription = null,
                                        tint = Color.Black,
                                        modifier = Modifier.size(12.dp)
                                    )
                                }
                            }
                            if (prog != null && !prog.watched && prog.durationMs > 0L && prog.positionMs > 5000L) {
                                val frac = (prog.positionMs.toFloat() / prog.durationMs.toFloat()).coerceIn(0f, 1f)
                                Box(
                                    modifier = Modifier
                                        .align(Alignment.BottomStart)
                                        .fillMaxWidth()
                                        .height(3.dp)
                                        .background(Color.Black.copy(alpha = 0.6f))
                                ) {
                                    Box(modifier = Modifier.fillMaxWidth(frac).height(3.dp).background(p.accent))
                                }
                            }
                        }

                        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = epTitle,
                                color = if (isCur) p.accent else p.text,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.SemiBold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            Text(
                                text = "${ep.deviceName} · ${MuxyTitleCleaner.formatBytes(ep.item.sizeBytes)}",
                                color = p.muted,
                                fontSize = 11.sp
                            )
                        }

                        if (!ep.isLocal && ep.online) {
                            Box(
                                modifier = Modifier
                                    .size(34.dp)
                                    .clip(CircleShape)
                                    .background(p.bg)
                                    .clickable { onDownload(ep) },
                                contentAlignment = Alignment.Center
                            ) {
                                Icon(
                                    imageVector = MuxyIcons.Transfers,
                                    contentDescription = "Download",
                                    tint = p.text,
                                    modifier = Modifier.size(16.dp)
                                )
                            }
                        }
                    }
                }
            } else {
                item {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 20.dp)
                            .clip(RoundedCornerShape(20.dp))
                            .background(p.surface)
                            .padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        DetailMetaRow("Source Device", "${activeEntry.deviceName} (${if (activeEntry.online) "Online" else "Offline"})")
                        DetailMetaRow("Format", (activeEntry.item.container ?: "VIDEO").uppercase())
                        DetailMetaRow("File Size", MuxyTitleCleaner.formatBytes(activeEntry.item.sizeBytes))
                        if (activeEntry.item.genres.isNotEmpty()) {
                            DetailMetaRow("Genres", activeEntry.item.genres.joinToString(", "))
                        }
                        DetailMetaRow("Path", activeEntry.item.relativePath)
                    }
                }
            }
        }
    }
}

@Composable
private fun DetailMetaRow(label: String, value: String) {
    val p = LocalMuxyPalette.current
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Text(label, color = p.muted, fontSize = 12.sp)
        Spacer(modifier = Modifier.width(12.dp))
        Text(
            value,
            color = p.text,
            fontSize = 12.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}
