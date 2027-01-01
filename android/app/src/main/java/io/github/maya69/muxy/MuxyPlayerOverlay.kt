package io.github.maya69.muxy

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.media3.common.MediaItem as ExoMediaItem
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.ui.PlayerView
import kotlinx.coroutines.delay

@Composable
fun MuxyPlayerOverlay(
    entry: CatalogEntry,
    streamUri: Uri,
    db: MuxyDb,
    onClose: () -> Unit
) {
    val context = LocalContext.current
    val exoPlayer = remember(streamUri) {
        ExoPlayer.Builder(context).build().apply {
            setMediaItem(ExoMediaItem.fromUri(streamUri))
            val resumePos = entry.progress?.positionMs ?: 0L
            if (resumePos > 5000L && entry.progress?.watched != true) {
                seekTo(resumePos)
            }
            prepare()
            playWhenReady = true
        }
    }

    fun persistProgress() {
        val dur = exoPlayer.duration
        if (dur <= 0L) return
        val pos = exoPlayer.currentPosition.coerceAtLeast(0L)
        db.upsertProgressLww(
            WatchProgress(
                canonicalKey = entry.item.canonicalKey,
                positionMs = pos,
                durationMs = dur,
                watched = MuxyStreamHelpers.isWatched(pos, dur),
                updatedAtMs = System.currentTimeMillis(),
                updatedByDeviceId = db.deviceId()
            )
        )
    }

    LaunchedEffect(exoPlayer) {
        while (true) {
            delay(5000L)
            persistProgress()
        }
    }

    DisposableEffect(exoPlayer) {
        onDispose {
            persistProgress()
            exoPlayer.release()
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black)
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Color(0xFF0F1215))
                    .padding(horizontal = 16.dp, vertical = 14.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = entry.item.title,
                        color = Color(0xFFE6EDF3),
                        fontSize = 15.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        text = "${entry.deviceName} · Direct Play",
                        color = Color(0xFF8D98A5),
                        fontSize = 11.sp
                    )
                }
                OutlinedButton(
                    onClick = {
                        persistProgress()
                        val intent = Intent(Intent.ACTION_VIEW).apply {
                            setDataAndType(streamUri, MuxyStreamHelpers.contentTypeForExt(entry.item.container))
                            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                        }
                        try {
                            context.startActivity(Intent.createChooser(intent, "Open in mpv / VLC"))
                        } catch (_: Exception) {
                        }
                    }
                ) {
                    Text("External Player", color = Color(0xFFE6EDF3), fontSize = 11.sp)
                }
                TextButton(onClick = {
                    persistProgress()
                    onClose()
                }) {
                    Text("Close", color = Color(0xFFE6EDF3), fontSize = 13.sp)
                }
            }

            AndroidView(
                factory = { ctx ->
                    PlayerView(ctx).apply {
                        player = exoPlayer
                        useController = true
                    }
                },
                modifier = Modifier.weight(1f).fillMaxWidth()
            )
        }
    }
}
