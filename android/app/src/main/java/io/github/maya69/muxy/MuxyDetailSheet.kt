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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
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

/**
 * Full-bleed native Android Detail screen (inspired by reference screens 2 & 3).
 * Shows hero artwork fading into the theme, prominent Play Now pill, download button,
 * metadata row, and episode number pills + cards when multiple episodes exist.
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
    val heroArt = activeEntry.item.backdropUrl ?: activeEntry.item.posterUrl ?: activeEntry.item.thumbnailUrl
    val resumeReady = activeEntry.progress != null &&
        !activeEntry.progress!!.watched &&
        activeEntry.progress!!.positionMs > 5000L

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
                        .height(410.dp)
                ) {
                    if (!heroArt.isNullOrBlank()) {
                        MuxyArtworkImage(
                            url = heroArt,
                            contentDescription = activeEntry.item.title,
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

                    // Bottom cinematic gradient fade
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

                    // Floating top bar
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

                    // Title & compact metadata anchored cleanly over fade
                    Column(
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .fillMaxWidth()
                            .padding(horizontal = 20.dp),
                        horizontalAlignment = Alignment.CenterHorizontally
                    ) {
                        Text(
                            text = activeEntry.item.title,
                            color = p.text,
                            fontSize = 26.sp,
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
                            if (activeEntry.item.genres.isNotEmpty()) {
                                Text(
                                    activeEntry.item.genres.first(),
                                    color = p.muted,
                                    fontSize = 12.sp
                                )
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

            // Overview + Prominent Play Now CTA (Reference Screen 2)
            item {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 20.dp, vertical = 14.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp)
                ) {
                    activeEntry.item.overview?.takeIf { it.isNotBlank() }?.let { ov ->
                        Text(
                            text = ov,
                            color = p.muted,
                            fontSize = 13.sp,
                            lineHeight = 19.sp,
                            maxLines = 4,
                            overflow = TextOverflow.Ellipsis
                        )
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
                            Text(
                                text = when {
                                    !activeEntry.online -> "Device Offline"
                                    resumeReady -> "Resume ${MuxyStreamHelpers.formatDuration(activeEntry.progress!!.positionMs)}"
                                    else -> "Play Now"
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

                    // Pill Tabs (Reference Screen 2)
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
                // Numbered Episode Pills (Reference Screen 3!)
                item {
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 20.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        items(relatedEpisodes, key = { it.item.id }) { ep ->
                            val isCur = ep.item.id == activeEntry.item.id
                            val num = ep.item.episode?.let { "%02d".format(it) } ?: "•"
                            Box(
                                modifier = Modifier
                                    .size(width = 48.dp, height = 42.dp)
                                    .clip(RoundedCornerShape(14.dp))
                                    .background(if (isCur) p.accent else p.surface)
                                    .clickable { activeEntry = ep },
                                contentAlignment = Alignment.Center
                            ) {
                                Text(
                                    text = num,
                                    color = if (isCur) p.accentInk else p.text,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.Bold
                                )
                            }
                        }
                    }
                    Spacer(modifier = Modifier.height(16.dp))
                    Text(
                        text = "Episodes",
                        color = p.text,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(horizontal = 20.dp, vertical = 4.dp)
                    )
                }

                items(relatedEpisodes, key = { "card-${it.item.id}" }) { ep ->
                    val thumb = ep.item.thumbnailUrl ?: ep.item.backdropUrl ?: ep.item.posterUrl
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 20.dp, vertical = 6.dp)
                            .clip(RoundedCornerShape(18.dp))
                            .background(if (ep.item.id == activeEntry.item.id) p.card else p.surface)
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
                                .size(width = 112.dp, height = 68.dp)
                                .clip(RoundedCornerShape(12.dp))
                                .background(p.bg),
                            contentAlignment = Alignment.Center
                        ) {
                            if (!thumb.isNullOrBlank()) {
                                MuxyArtworkImage(
                                    url = thumb,
                                    contentDescription = ep.item.title,
                                    modifier = if (ep.online) Modifier.fillMaxSize()
                                    else Modifier.fillMaxSize().alpha(0.4f).blur(5.dp)
                                )
                            }
                            Box(
                                modifier = Modifier
                                    .size(28.dp)
                                    .clip(CircleShape)
                                    .background(Color.White.copy(alpha = 0.85f)),
                                contentAlignment = Alignment.Center
                            ) {
                                Icon(
                                    imageVector = MuxyIcons.Play,
                                    contentDescription = null,
                                    tint = Color.Black,
                                    modifier = Modifier.size(14.dp)
                                )
                            }
                        }

                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = ep.item.title,
                                color = p.text,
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
                // Clean technical details card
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
