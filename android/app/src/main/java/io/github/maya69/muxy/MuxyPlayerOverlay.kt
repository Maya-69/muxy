package io.github.maya69.muxy

import android.app.Activity
import android.content.Intent
import android.content.pm.ActivityInfo
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.WindowManager
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import dev.jdtech.mpv.MPVLib
import kotlinx.coroutines.delay
import org.json.JSONArray

data class MpvTrackItem(
    val id: Int,
    val label: String,
    val codec: String?,
    val selected: Boolean
)

private fun parseMpvTracks(rawJson: String?): Pair<List<MpvTrackItem>, List<MpvTrackItem>> {
    if (rawJson.isNullOrBlank()) return emptyList<MpvTrackItem>() to emptyList()
    val audio = mutableListOf<MpvTrackItem>()
    val subs = mutableListOf<MpvTrackItem>()
    try {
        val arr = JSONArray(rawJson)
        for (i in 0 until arr.length()) {
            val t = arr.optJSONObject(i) ?: continue
            val type = t.optString("type", "")
            val id = t.optInt("id", 0)
            val title = t.optString("title", "").ifBlank { null }
            val lang = t.optString("lang", "").ifBlank { null }
            val codec = t.optString("codec", "").ifBlank { null }
            val selected = t.optBoolean("selected", false)
            val label = when {
                title != null && lang != null -> "$title ($lang)"
                title != null -> title
                lang != null && codec != null -> "${lang.uppercase()} ($codec)"
                lang != null -> lang.uppercase()
                codec != null -> "Track $id ($codec)"
                else -> "Track $id"
            }
            val item = MpvTrackItem(id = id, label = label, codec = codec, selected = selected)
            when (type) {
                "audio" -> audio.add(item)
                "sub" -> subs.add(item)
            }
        }
    } catch (_: Exception) {
    }
    return audio to subs
}

private val PLAYER_SPEEDS = listOf(0.5, 0.75, 1.0, 1.25, 1.5, 2.0)

@Composable
fun MuxyPlayerOverlay(
    entry: CatalogEntry,
    streamUri: Uri,
    db: MuxyDb,
    onClose: () -> Unit
) {
    val context = LocalContext.current
    val activity = context as? Activity

    var paused by remember { mutableStateOf(false) }
    var posSec by remember { mutableDoubleStateOf((entry.progress?.positionMs ?: 0L) / 1000.0) }
    var durSec by remember { mutableDoubleStateOf((entry.progress?.durationMs ?: 0L) / 1000.0) }
    var seekingSec by remember { mutableStateOf<Double?>(null) }
    var controlsVisible by remember { mutableStateOf(true) }
    var locked by remember { mutableStateOf(false) }
    var hwdecMode by remember { mutableStateOf("mediacodec-copy") }
    var speed by remember { mutableDoubleStateOf(1.0) }
    var subDelay by remember { mutableDoubleStateOf(0.0) }
    var zoomMode by remember { mutableIntStateOf(0) } // 0 = Fit, 1 = Fill
    var audioTracks by remember { mutableStateOf(emptyList<MpvTrackItem>()) }
    var subTracks by remember { mutableStateOf(emptyList<MpvTrackItem>()) }
    var showAudioDialog by remember { mutableStateOf(false) }
    var showSubDialog by remember { mutableStateOf(false) }
    var showSpeedDialog by remember { mutableStateOf(false) }
    var loaded by remember { mutableStateOf(false) }
    var surfaceAttached by remember { mutableStateOf(false) }
    var buffering by remember { mutableStateOf(true) }
    var fileLoaded by remember { mutableStateOf(false) }
    var playerError by remember { mutableStateOf<String?>(null) }
    val mainHandler = remember { Handler(Looper.getMainLooper()) }

    val mpv = remember(streamUri) {
        try {
            MPVLib.create(context.applicationContext)?.apply {
                setOptionString("vo", "gpu")
                setOptionString("gpu-context", "android")
                setOptionString("opengl-es", "yes")
                setOptionString("hwdec", "mediacodec-copy")
                setOptionString("hwdec-codecs", "all")
                setOptionString("ao", "audiotrack,opensles")
                setOptionString("force-window", "yes")
                setOptionString("keep-open", "no")
                setOptionString("ytdl", "no")
                setOptionString("sub-auto", "fuzzy")
                setOptionString("sub-font-size", "42")
                // Fast-start & resilient HTTP streaming over Tailscale / LAN
                setOptionString("cache", "yes")
                setOptionString("cache-secs", "20")
                setOptionString("cache-pause", "yes")
                setOptionString("cache-pause-wait", "1")
                setOptionString("stream-buffer-size", "1MiB")
                setOptionString("demuxer-readahead-secs", "15")
                setOptionString("demuxer-max-bytes", "48MiB")
                setOptionString("demuxer-max-back-bytes", "16MiB")
                setOptionString("hr-seek-framedrop", "yes")
                setOptionString("network-timeout", "15")
                setOptionString("demuxer-lavf-o", "reconnect=1,reconnect_streamed=1,reconnect_delay_max=5")
                init()
                requestLogMessages("error")
                observeProperty("pause", MPVLib.MpvFormat.MPV_FORMAT_FLAG)
                observeProperty("paused-for-cache", MPVLib.MpvFormat.MPV_FORMAT_FLAG)
                observeProperty("time-pos", MPVLib.MpvFormat.MPV_FORMAT_DOUBLE)
                observeProperty("duration", MPVLib.MpvFormat.MPV_FORMAT_DOUBLE)
                observeProperty("speed", MPVLib.MpvFormat.MPV_FORMAT_DOUBLE)
            }
        } catch (e: Throwable) {
            playerError = "libmpv init failed: ${e.message}"
            buffering = false
            null
        }
    }

    fun persistProgress() {
        if (durSec <= 1.0) return
        val posMs = (posSec.coerceAtLeast(0.0) * 1000.0).toLong()
        val durMs = (durSec.coerceAtLeast(0.0) * 1000.0).toLong()
        db.upsertProgressLww(
            WatchProgress(
                canonicalKey = entry.item.canonicalKey,
                positionMs = posMs,
                durationMs = durMs,
                watched = MuxyStreamHelpers.isWatched(posMs, durMs),
                updatedAtMs = System.currentTimeMillis(),
                updatedByDeviceId = db.deviceId()
            )
        )
    }

    fun refreshTracks() {
        val m = mpv ?: return
        try {
            val (a, s) = parseMpvTracks(m.getPropertyString("track-list"))
            audioTracks = a
            subTracks = s
        } catch (_: Exception) {
        }
    }

    fun loadTarget() {
        val m = mpv ?: return
        if (loaded) return
        loaded = true
        buffering = true
        playerError = null
        val resumeMs = entry.progress?.positionMs ?: 0L
        if (resumeMs > 5000L && entry.progress?.watched != true) {
            m.setPropertyString("start", "%.1f".format(java.util.Locale.US, resumeMs / 1000.0))
        } else {
            m.setPropertyString("start", "none")
        }
        val target = if (streamUri.scheme == "content") {
            try {
                val pfd = context.contentResolver.openFileDescriptor(streamUri, "r")
                if (pfd != null) "fd://${pfd.detachFd()}" else streamUri.toString()
            } catch (e: Exception) {
                playerError = "Cannot open local file: ${e.message}"
                buffering = false
                return
            }
        } else {
            streamUri.toString()
        }
        m.command(arrayOf("loadfile", target, "replace"))
    }

    // Keep screen awake, switch to landscape & hide system bars while playing
    DisposableEffect(Unit) {
        val prevOrientation = activity?.requestedOrientation ?: ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        val window = activity?.window
        val insetsController = window?.let { WindowCompat.getInsetsController(it, it.decorView) }
        activity?.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        window?.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        insetsController?.systemBarsBehavior =
            WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        insetsController?.hide(WindowInsetsCompat.Type.systemBars())
        onDispose {
            insetsController?.show(WindowInsetsCompat.Type.systemBars())
            window?.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            activity?.requestedOrientation = prevOrientation
        }
    }

    DisposableEffect(mpv) {
        val m = mpv
        val observer = object : MPVLib.EventObserver {
            override fun event(eventId: Int) {
                mainHandler.post {
                    when (eventId) {
                        MPVLib.MpvEvent.MPV_EVENT_START_FILE -> {
                            buffering = true
                            fileLoaded = false
                        }
                        MPVLib.MpvEvent.MPV_EVENT_FILE_LOADED -> {
                            fileLoaded = true
                            refreshTracks()
                        }
                        MPVLib.MpvEvent.MPV_EVENT_VIDEO_RECONFIG,
                        MPVLib.MpvEvent.MPV_EVENT_PLAYBACK_RESTART -> {
                            buffering = false
                            fileLoaded = true
                            playerError = null
                        }
                    }
                }
            }

            override fun eventEndFile(reason: Int, error: Int) {
                mainHandler.post {
                    buffering = false
                    // MPV_END_FILE_REASON_ERROR == 4
                    if (reason == 4 && error != 0) {
                        playerError = "Playback failed (mpv error $error). Tap External to try VLC/mpv."
                    }
                }
            }

            override fun eventProperty(property: String, value: Boolean) {
                mainHandler.post {
                    when (property) {
                        "pause" -> paused = value
                        "paused-for-cache" -> buffering = value || (!fileLoaded && playerError == null)
                    }
                }
            }

            override fun eventProperty(property: String, value: Double) {
                mainHandler.post {
                    when (property) {
                        "time-pos" -> if (seekingSec == null && value >= 0.0) {
                            posSec = value
                            if (buffering && value > 0.0) buffering = false
                        }
                        "duration" -> if (value > 0.0) durSec = value
                        "speed" -> speed = value
                    }
                }
            }
        }
        val logObserver = object : MPVLib.LogObserver {
            override fun logMessage(prefix: String, level: Int, text: String) {
                if (level <= MPVLib.MpvLogLevel.MPV_LOG_LEVEL_ERROR) {
                    val clean = text.trim()
                    if (clean.isNotEmpty()) {
                        android.util.Log.e("MuxyMpv", "[$prefix] $clean")
                        if (level <= MPVLib.MpvLogLevel.MPV_LOG_LEVEL_FATAL) {
                            mainHandler.post {
                                playerError = "Player error: $clean"
                                buffering = false
                            }
                        }
                    }
                }
            }
        }
        m?.addObserver(observer)
        m?.addLogObserver(logObserver)
        onDispose {
            persistProgress()
            m?.removeLogObserver(logObserver)
            m?.removeObserver(observer)
            try {
                m?.setPropertyString("vo", "null")
                if (surfaceAttached) {
                    m?.detachSurface()
                    surfaceAttached = false
                }
                m?.command(arrayOf("stop"))
                m?.destroy()
            } catch (_: Exception) {
            }
        }
    }

    LaunchedEffect(mpv) {
        while (mpv != null) {
            refreshTracks()
            persistProgress()
            delay(3500L)
        }
    }

    // Auto-hide controls while playing
    LaunchedEffect(controlsVisible, paused, locked, showAudioDialog, showSubDialog, showSpeedDialog) {
        if (controlsVisible && !paused && !locked && !showAudioDialog && !showSubDialog && !showSpeedDialog) {
            delay(4000L)
            controlsVisible = false
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black)
            .clickable(
                indication = null,
                interactionSource = remember { MutableInteractionSource() }
            ) {
                controlsVisible = !controlsVisible
            }
    ) {
        if (mpv != null) {
            AndroidView(
                factory = { ctx ->
                    SurfaceView(ctx).apply {
                        holder.addCallback(object : SurfaceHolder.Callback {
                            override fun surfaceCreated(holder: SurfaceHolder) {
                                mpv.attachSurface(holder.surface)
                                surfaceAttached = true
                                mpv.setPropertyString("force-window", "yes")
                                mpv.setPropertyString("vo", "gpu")
                                loadTarget()
                            }

                            override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
                                if (width > 0 && height > 0) {
                                    mpv.setPropertyString("android-surface-size", "${width}x${height}")
                                }
                            }

                            override fun surfaceDestroyed(holder: SurfaceHolder) {
                                // Detach VO before releasing surface so libmpv never hits "Missing surface pointer"
                                mpv.setPropertyString("vo", "null")
                                mpv.detachSurface()
                                surfaceAttached = false
                            }
                        })
                    }
                },
                modifier = Modifier.fillMaxSize()
            )
        }

        if (buffering && playerError == null) {
            Column(
                modifier = Modifier.align(Alignment.Center),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                CircularProgressIndicator(
                    color = Color(0xFFE6EDF3),
                    strokeWidth = 3.dp,
                    modifier = Modifier.size(36.dp)
                )
                Text(
                    text = if (fileLoaded) "Buffering…" else "Connecting to ${entry.deviceName}…",
                    color = Color(0xFFE6EDF3),
                    fontSize = 12.sp
                )
            }
        }

        if (playerError != null) {
            Column(
                modifier = Modifier
                    .align(Alignment.Center)
                    .clip(RoundedCornerShape(16.dp))
                    .background(Color(0xDD11161C))
                    .border(1.dp, Color(0x55FCA5A5), RoundedCornerShape(16.dp))
                    .padding(horizontal = 20.dp, vertical = 14.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text(playerError!!, color = Color(0xFFFCA5A5), fontSize = 13.sp)
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    PlayerPill("Retry") {
                        loaded = false
                        loadTarget()
                    }
                    PlayerPill("External Player") {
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
                }
            }
        }

        AnimatedVisibility(
            visible = controlsVisible,
            enter = fadeIn(),
            exit = fadeOut(),
            modifier = Modifier.fillMaxSize()
        ) {
            if (locked) {
                Box(modifier = Modifier.fillMaxSize()) {
                    TextButton(
                        onClick = { locked = false },
                        modifier = Modifier
                            .align(Alignment.CenterStart)
                            .padding(24.dp)
                            .clip(CircleShape)
                            .background(Color(0xBB0F1215))
                    ) {
                        Text("Unlock", color = Color(0xFFE6EDF3), fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                    }
                }
            } else {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(
                            Brush.verticalGradient(
                                listOf(Color(0xAA000000), Color.Transparent, Color(0xBB000000))
                            )
                        )
                        .padding(horizontal = 20.dp, vertical = 14.dp),
                    verticalArrangement = Arrangement.SpaceBetween
                ) {
                    // Top bar
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier.weight(1f)
                        ) {
                            PlayerPill("← Back") {
                                persistProgress()
                                onClose()
                            }
                            Spacer(modifier = Modifier.width(10.dp))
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
                                    text = "${entry.deviceName} · mpv Direct Play",
                                    color = Color(0xFFB5C0CC),
                                    fontSize = 11.sp
                                )
                            }
                        }
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            PlayerPill(if (hwdecMode == "no") "SW" else "HW") {
                                val next = if (hwdecMode == "no") "mediacodec-copy" else "no"
                                hwdecMode = next
                                mpv?.setPropertyString("hwdec", next)
                            }
                            PlayerPill("Lock") { locked = true }
                            PlayerPill("External") {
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
                        }
                    }

                    // Center playback controls
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.Center,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        PlayerPill("−10s", padH = 18, padV = 10) {
                            mpv?.command(arrayOf("seek", "-10", "relative"))
                        }
                        Spacer(modifier = Modifier.width(24.dp))
                        Box(
                            modifier = Modifier
                                .size(62.dp)
                                .clip(CircleShape)
                                .background(Color(0xFFE6EDF3))
                                .clickable {
                                    val next = !paused
                                    paused = next
                                    mpv?.setPropertyBoolean("pause", next)
                                },
                            contentAlignment = Alignment.Center
                        ) {
                            Text(
                                text = if (paused) "▶" else "❚❚",
                                color = Color(0xFF0F1215),
                                fontSize = 20.sp,
                                fontWeight = FontWeight.Bold
                            )
                        }
                        Spacer(modifier = Modifier.width(24.dp))
                        PlayerPill("+10s", padH = 18, padV = 10) {
                            mpv?.command(arrayOf("seek", "10", "relative"))
                        }
                    }

                    // Bottom seekbar & track/speed controls
                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        val displayPos = seekingSec ?: posSec
                        val maxDur = durSec.coerceAtLeast(1.0)
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            Text(
                                MuxyStreamHelpers.formatDuration((displayPos * 1000).toLong()),
                                color = Color(0xFFE6EDF3),
                                fontSize = 11.sp
                            )
                            Slider(
                                value = displayPos.coerceIn(0.0, maxDur).toFloat(),
                                onValueChange = { seekingSec = it.toDouble() },
                                onValueChangeFinished = {
                                    seekingSec?.let { target ->
                                        posSec = target
                                        mpv?.command(arrayOf("seek", target.toString(), "absolute"))
                                    }
                                    seekingSec = null
                                },
                                valueRange = 0f..maxDur.toFloat(),
                                colors = SliderDefaults.colors(
                                    thumbColor = Color(0xFFE6EDF3),
                                    activeTrackColor = Color(0xFFE6EDF3),
                                    inactiveTrackColor = Color.White.copy(alpha = 0.25f)
                                ),
                                modifier = Modifier.weight(1f)
                            )
                            Text(
                                if (durSec > 0.0) MuxyStreamHelpers.formatDuration((durSec * 1000).toLong()) else "—",
                                color = Color(0xFFB5C0CC),
                                fontSize = 11.sp
                            )
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally)
                        ) {
                            PlayerPill("Audio (${audioTracks.size})") {
                                refreshTracks()
                                showAudioDialog = true
                            }
                            PlayerPill("Subs (${subTracks.size})") {
                                refreshTracks()
                                showSubDialog = true
                            }
                            PlayerPill("${"%.2g".format(speed)}x") {
                                showSpeedDialog = true
                            }
                            PlayerPill(if (zoomMode == 0) "Fit" else "Fill") {
                                val next = if (zoomMode == 0) 1 else 0
                                zoomMode = next
                                mpv?.setPropertyDouble("panscan", if (next == 1) 1.0 else 0.0)
                            }
                            PlayerPill("Sub−") {
                                subDelay -= 0.2
                                mpv?.setPropertyDouble("sub-delay", subDelay)
                            }
                            PlayerPill("Sub+") {
                                subDelay += 0.2
                                mpv?.setPropertyDouble("sub-delay", subDelay)
                            }
                        }
                    }
                }
            }
        }
    }

    if (showAudioDialog) {
        TrackPickerDialog(
            title = "Audio Track",
            tracks = audioTracks,
            includeOff = false,
            onSelect = { id ->
                mpv?.setPropertyInt("aid", id)
                refreshTracks()
                showAudioDialog = false
            },
            onDismiss = { showAudioDialog = false }
        )
    }

    if (showSubDialog) {
        TrackPickerDialog(
            title = "Subtitles",
            tracks = subTracks,
            includeOff = true,
            onSelect = { id ->
                mpv?.setPropertyString("sid", if (id > 0) id.toString() else "no")
                refreshTracks()
                showSubDialog = false
            },
            onDismiss = { showSubDialog = false }
        )
    }

    if (showSpeedDialog) {
        AlertDialog(
            onDismissRequest = { showSpeedDialog = false },
            containerColor = Color(0xFF1A2128),
            title = { Text("Playback Speed", color = Color(0xFFE6EDF3), fontSize = 16.sp, fontWeight = FontWeight.Bold) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    PLAYER_SPEEDS.forEach { spd ->
                        val active = kotlin.math.abs(speed - spd) < 0.01
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(12.dp))
                                .background(if (active) Color(0xFFE6EDF3) else Color.Transparent)
                                .clickable {
                                    speed = spd
                                    mpv?.setPropertyDouble("speed", spd)
                                    showSpeedDialog = false
                                }
                                .padding(horizontal = 14.dp, vertical = 10.dp)
                        ) {
                            Text(
                                "${spd}x",
                                color = if (active) Color(0xFF0F1215) else Color(0xFFE6EDF3),
                                fontWeight = if (active) FontWeight.Bold else FontWeight.Normal,
                                fontSize = 14.sp
                            )
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { showSpeedDialog = false }) {
                    Text("Close", color = Color(0xFF8D98A5))
                }
            }
        )
    }
}

@Composable
private fun PlayerPill(
    text: String,
    padH: Int = 12,
    padV: Int = 7,
    onClick: () -> Unit
) {
    Text(
        text = text,
        color = Color(0xFFE6EDF3),
        fontSize = 12.sp,
        fontWeight = FontWeight.Medium,
        modifier = Modifier
            .clip(CircleShape)
            .background(Color(0xBB161D24))
            .border(1.dp, Color.White.copy(alpha = 0.16f), CircleShape)
            .clickable(onClick = onClick)
            .padding(horizontal = padH.dp, vertical = padV.dp)
    )
}

@Composable
private fun TrackPickerDialog(
    title: String,
    tracks: List<MpvTrackItem>,
    includeOff: Boolean,
    onSelect: (Int) -> Unit,
    onDismiss: () -> Unit
) {
    val noneSelected = tracks.none { it.selected }
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = Color(0xFF1A2128),
        title = { Text(title, color = Color(0xFFE6EDF3), fontSize = 16.sp, fontWeight = FontWeight.Bold) },
        text = {
            LazyColumn(
                modifier = Modifier.height(220.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp)
            ) {
                if (includeOff) {
                    item {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(12.dp))
                                .background(if (noneSelected) Color(0xFFE6EDF3) else Color.Transparent)
                                .clickable { onSelect(0) }
                                .padding(horizontal = 14.dp, vertical = 10.dp)
                        ) {
                            Text(
                                "Off",
                                color = if (noneSelected) Color(0xFF0F1215) else Color(0xFFE6EDF3),
                                fontWeight = if (noneSelected) FontWeight.Bold else FontWeight.Normal,
                                fontSize = 13.sp
                            )
                        }
                    }
                }
                if (tracks.isEmpty()) {
                    item {
                        Text(
                            "No tracks reported yet.",
                            color = Color(0xFF8D98A5),
                            fontSize = 12.sp,
                            modifier = Modifier.padding(10.dp)
                        )
                    }
                }
                items(tracks, key = { it.id }) { t ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(12.dp))
                            .background(if (t.selected) Color(0xFFE6EDF3) else Color.Transparent)
                            .clickable { onSelect(t.id) }
                            .padding(horizontal = 14.dp, vertical = 10.dp)
                    ) {
                        Text(
                            t.label,
                            color = if (t.selected) Color(0xFF0F1215) else Color(0xFFE6EDF3),
                            fontWeight = if (t.selected) FontWeight.Bold else FontWeight.Normal,
                            fontSize = 13.sp
                        )
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) {
                Text("Close", color = Color(0xFF8D98A5))
            }
        }
    )
}
