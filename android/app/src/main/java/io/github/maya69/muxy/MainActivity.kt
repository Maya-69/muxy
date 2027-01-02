package io.github.maya69.muxy

import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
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
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.documentfile.provider.DocumentFile
import com.google.zxing.BarcodeFormat
import com.google.zxing.qrcode.QRCodeWriter
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.security.MessageDigest
import java.security.SecureRandom

private enum class MuxyTab(val label: String, val icon: ImageVector) {
    HOME("Home", MuxyIcons.Home),
    LIBRARY("Library", MuxyIcons.Library),
    TRANSFERS("Queue", MuxyIcons.Transfers),
    FOLDERS("Folders", MuxyIcons.Folder),
    DEVICES("Devices", MuxyIcons.Devices)
}

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val db = MuxyDb.getInstance(this)
        setContent {
            MuxyRoot(db = db)
        }
    }
}

@Composable
private fun MuxyRoot(db: MuxyDb) {
    val context = LocalContext.current
    var themeId by remember { mutableStateOf(MuxyUiPrefs.loadThemeId(context)) }
    var animationsEnabled by remember { mutableStateOf(MuxyUiPrefs.loadAnimationsEnabled(context)) }
    val target = remember(themeId) { MuxyUiPrefs.paletteById(themeId) }

    val animDur = if (animationsEnabled) 260 else 0
    val bg by animateColorAsState(target.bg, tween(animDur), label = "bg")
    val navBg by animateColorAsState(target.navBg, tween(animDur), label = "navBg")
    val surface by animateColorAsState(target.surface, tween(animDur), label = "surface")
    val card by animateColorAsState(target.card, tween(animDur), label = "card")
    val accent by animateColorAsState(target.accent, tween(animDur), label = "accent")
    val accentInk by animateColorAsState(target.accentInk, tween(animDur), label = "accentInk")

    val palette = target.copy(
        bg = bg,
        navBg = navBg,
        surface = surface,
        card = card,
        accent = accent,
        accentInk = accentInk
    )

    CompositionLocalProvider(LocalMuxyPalette provides palette) {
        MaterialTheme(
            colorScheme = darkColorScheme(
                primary = palette.accent,
                onPrimary = palette.accentInk,
                background = palette.bg,
                onBackground = palette.text,
                surface = palette.card,
                onSurface = palette.text
            )
        ) {
            Surface(modifier = Modifier.fillMaxSize(), color = palette.bg) {
                MuxyApp(
                    db = db,
                    themeId = themeId,
                    animationsEnabled = animationsEnabled,
                    onSelectTheme = { id ->
                        themeId = id
                        MuxyUiPrefs.saveThemeId(context, id)
                    },
                    onToggleAnimations = { enabled ->
                        animationsEnabled = enabled
                        MuxyUiPrefs.saveAnimationsEnabled(context, enabled)
                    }
                )
            }
        }
    }
}

private fun generateQrBitmap(content: String, size: Int = 420): Bitmap {
    val matrix = QRCodeWriter().encode(content, BarcodeFormat.QR_CODE, size, size)
    val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
    for (x in 0 until size) {
        for (y in 0 until size) {
            bmp.setPixel(x, y, if (matrix[x, y]) 0xFF0D1014.toInt() else 0xFFFFFFFF.toInt())
        }
    }
    return bmp
}

private fun quickHash(seed: String): String {
    val digest = MessageDigest.getInstance("SHA-256").digest(seed.toByteArray())
    return digest.joinToString("") { "%02x".format(it) }.take(24)
}

private fun scanSafFolder(context: android.content.Context, db: MuxyDb, folder: SharedFolder): Int {
    val root = DocumentFile.fromTreeUri(context, Uri.parse(folder.path)) ?: return 0
    val found = mutableListOf<MediaItem>()
    val now = System.currentTimeMillis()
    fun walk(dir: DocumentFile, prefix: String) {
        dir.listFiles().forEach { child ->
            val name = child.name ?: return@forEach
            val rel = if (prefix.isEmpty()) name else "$prefix/$name"
            if (child.isDirectory) {
                walk(child, rel)
            } else {
                val ext = name.substringAfterLast('.', "").lowercase()
                if (ext in MuxyDefaults.VIDEO_EXTENSIONS) {
                    val size = child.length()
                    val mtime = child.lastModified()
                    val hash = quickHash("${folder.id}:$rel:$size:$mtime")
                    found.add(
                        MediaItem(
                            id = hash,
                            canonicalKey = "hash:$hash",
                            folderId = folder.id,
                            relativePath = rel,
                            title = MuxyTitleCleaner.clean(name),
                            category = folder.category,
                            sizeBytes = size,
                            mtimeMs = mtime,
                            fastHash = hash,
                            container = ext,
                            updatedAtMs = now
                        )
                    )
                }
            }
        }
    }
    walk(root, "")
    db.upsertItems(db.deviceId(), found)
    return found.size
}

@Composable
private fun MuxyApp(
    db: MuxyDb,
    themeId: String,
    animationsEnabled: Boolean,
    onSelectTheme: (String) -> Unit,
    onToggleAnimations: (Boolean) -> Unit
) {
    val p = LocalMuxyPalette.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var tab by remember { mutableStateOf(MuxyTab.HOME) }
    var showSettings by remember { mutableStateOf(false) }
    var folders by remember { mutableStateOf(emptyList<SharedFolder>()) }
    var catalog by remember { mutableStateOf(emptyList<CatalogEntry>()) }
    var peers by remember { mutableStateOf(emptyList<PeerDevice>()) }
    var transfers by remember { mutableStateOf(emptyList<TransferJob>()) }
    var selectedDetail by remember { mutableStateOf<CatalogEntry?>(null) }
    var selectedCategory by remember { mutableStateOf(FolderCategory.MOVIES) }
    var libraryFilter by remember { mutableStateOf("All") }
    var statusText by remember { mutableStateOf<String?>(null) }
    var hostRunning by remember { mutableStateOf(MuxyHostService.isRunning) }

    var pairingSession by remember { mutableStateOf<PairingSession?>(null) }
    var remoteAddress by remember { mutableStateOf("") }
    var remotePin by remember { mutableStateOf("") }
    var playingPair by remember { mutableStateOf<Pair<CatalogEntry, Uri>?>(null) }

    fun openEntry(entry: CatalogEntry) {
        if (!entry.online) {
            statusText = "${entry.deviceName} is offline."
            return
        }
        val uri: Uri? = if (entry.isLocal) {
            val pair = db.findLocalItemWithFolder(entry.item.id) ?: return
            var doc = DocumentFile.fromTreeUri(context, Uri.parse(pair.second.path))
            val parts = pair.first.relativePath.replace('\\', '/').split('/').filter { it.isNotEmpty() }
            for (part in parts) {
                doc = doc?.findFile(part)
            }
            doc?.uri
        } else {
            val peer = db.findPeerById(entry.deviceId)
            val addr = peer?.addresses?.firstOrNull()
            if (peer != null && addr != null) {
                val base = MuxyPeerClient.normalizeBaseUrl(addr)
                Uri.parse("$base/api/v1/stream/${entry.item.id}?token=${peer.authToken}")
            } else null
        }
        if (uri != null) {
            playingPair = entry to uri
        } else {
            statusText = "Could not resolve media stream for ${entry.item.title}."
        }
    }

    fun reload() {
        folders = db.listFolders()
        catalog = db.mergedCatalog()
        peers = db.listPeers()
        transfers = MuxyTransferService.listMergedTransfers(db)
        hostRunning = MuxyHostService.isRunning
    }

    fun startDownload(entry: CatalogEntry) {
        val res = MuxyTransferService.enqueueDownload(context, db, entry)
        res.onSuccess {
            statusText = "Queued ${entry.item.title} -> ${MuxyDefaults.DEFAULT_DOWNLOAD_FOLDER}"
            selectedDetail = null
            tab = MuxyTab.TRANSFERS
            reload()
        }.onFailure { err ->
            statusText = err.message ?: "Could not start download"
        }
    }

    val folderPicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocumentTree()
    ) { uri ->
        if (uri != null) {
            try {
                context.contentResolver.takePersistableUriPermission(
                    uri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION
                )
            } catch (_: Exception) {
            }
            val label = DocumentFile.fromTreeUri(context, uri)?.name ?: "Shared Folder"
            val folder = db.addFolder(label, uri.toString(), selectedCategory)
            scope.launch {
                val count = withContext(Dispatchers.IO) { scanSafFolder(context, db, folder) }
                statusText = "Added ${folder.label} ($count video file(s))"
                reload()
            }
        }
    }

    val qrScanner = rememberLauncherForActivityResult(contract = ScanContract()) { result ->
        val raw = result.contents ?: return@rememberLauncherForActivityResult
        val parsed = MuxyPeerClient.parseQrPayload(raw)
        parsed.onFailure {
            statusText = it.message ?: "Invalid QR code."
        }.onSuccess { qr ->
            statusText = "Pairing with ${qr.deviceName}..."
            scope.launch {
                val pairRes = withContext(Dispatchers.IO) { MuxyPeerClient.pairFromQr(db, qr) }
                pairRes.onSuccess { dev ->
                    statusText = "Paired with ${dev.name}"
                    reload()
                }.onFailure { err ->
                    statusText = err.message ?: "Could not reach ${qr.deviceName}."
                }
            }
        }
    }

    val notifPermLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission()
    ) { _ -> }

    LaunchedEffect(Unit) {
        db.recoverInterruptedTransfers()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = context.checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) ==
                android.content.pm.PackageManager.PERMISSION_GRANTED
            if (!granted) notifPermLauncher.launch(android.Manifest.permission.POST_NOTIFICATIONS)
        }
        if (!MuxyHostService.isRunning) {
            MuxyHostService.startSafely(context)
        }
        reload()
        while (isActive) {
            withContext(Dispatchers.IO) {
                try {
                    MuxyPeerClient.syncAllPeers(db)
                } catch (_: Exception) {
                }
            }
            reload()
            delay(5000L)
        }
    }

    // Auto-clear transient status banner after 4s
    LaunchedEffect(statusText) {
        if (statusText != null) {
            delay(4000L)
            statusText = null
        }
    }

    val hasActiveTransfers = transfers.any {
        it.status == TransferStatus.QUEUED || it.status == TransferStatus.RUNNING || it.status == TransferStatus.VERIFYING
    }
    LaunchedEffect(hasActiveTransfers, tab) {
        while (isActive && (hasActiveTransfers || tab == MuxyTab.TRANSFERS)) {
            transfers = MuxyTransferService.listMergedTransfers(db)
            delay(500L)
        }
    }

    // Hierarchical back navigation (Bug #4: never exit app when inside Settings, Detail, or sub-tabs!)
    BackHandler(enabled = showSettings || selectedDetail != null || tab != MuxyTab.HOME) {
        when {
            showSettings -> showSettings = false
            selectedDetail != null -> selectedDetail = null
            tab != MuxyTab.HOME -> tab = MuxyTab.HOME
        }
    }

    // Full-screen Settings overlay
    if (showSettings) {
        MuxySettingsScreen(
            currentThemeId = themeId,
            animationsEnabled = animationsEnabled,
            hostRunning = hostRunning,
            tmdbConfigured = !db.getMeta("tmdb_api_key").isNullOrBlank(),
            onSelectTheme = onSelectTheme,
            onToggleAnimations = onToggleAnimations,
            onToggleHost = {
                val intent = Intent(context, MuxyHostService::class.java)
                if (hostRunning) {
                    context.stopService(intent)
                    hostRunning = false
                } else if (MuxyHostService.startSafely(context)) {
                    hostRunning = true
                }
            },
            onFetchArtwork = {
                statusText = "Fetching posters & thumbnails..."
                showSettings = false
                scope.launch {
                    val count = withContext(Dispatchers.IO) { MuxyMetadataEnricher.enrichCatalog(context, db) }
                    statusText = "Updated artwork for $count item(s)"
                    reload()
                }
            },
            onBack = { showSettings = false }
        )
    } else if (selectedDetail != null) {
        // Full-bleed native Detail Screen (Reference screens 2 & 3!)
        val entry = selectedDetail!!
        val showKey = normalizeAndroidShowKey(entry.item.title)
        val related = catalog
            .filter { normalizeAndroidShowKey(it.item.title) == showKey }
            .sortedWith(
                compareBy(
                    { it.item.season ?: 0 },
                    { extractAndroidEpisodeNumber(it) ?: 9999 },
                    { it.item.relativePath }
                )
            )
        MuxyDetailScreen(
            entry = entry,
            relatedEpisodes = related,
            onBack = { selectedDetail = null },
            onPlay = { target ->
                selectedDetail = null
                openEntry(target)
            },
            onDownload = { target -> startDownload(target) }
        )
    } else {
        // Main Scaffold with clean Top Header + Smooth Animated Tabs + Native Bottom Navigation Bar
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Brush.verticalGradient(listOf(p.surface.copy(alpha = 0.55f), p.bg, p.bg)))
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
            ) {
                // Clean Native Top Header (Ref #1: circular button left, centered title, bell/badge right)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Box(
                        modifier = Modifier
                            .size(40.dp)
                            .clip(CircleShape)
                            .background(p.card.copy(alpha = 0.85f))
                            .border(1.dp, Color.White.copy(alpha = 0.08f), CircleShape)
                            .clickable { showSettings = true },
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(MuxyIcons.Settings, contentDescription = "Settings", tint = p.text, modifier = Modifier.size(19.dp))
                    }

                    if (tab == MuxyTab.HOME) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Icon(
                                painter = painterResource(id = R.drawable.ic_stat_muxy),
                                contentDescription = "Muxy logo",
                                tint = p.text,
                                modifier = Modifier.size(26.dp)
                            )
                            Image(
                                painter = painterResource(id = R.drawable.ic_muxy_wordmark),
                                contentDescription = "muxy",
                                colorFilter = ColorFilter.tint(p.text),
                                contentScale = ContentScale.Fit,
                                modifier = Modifier.height(22.dp)
                            )
                        }
                    } else {
                        Text(
                            text = tab.label,
                            color = p.text,
                            fontSize = 18.sp,
                            fontWeight = FontWeight.Bold,
                            letterSpacing = 0.3.sp
                        )
                    }

                    Box(
                        modifier = Modifier
                            .size(40.dp)
                            .clip(CircleShape)
                            .background(p.card.copy(alpha = 0.85f))
                            .border(1.dp, Color.White.copy(alpha = 0.08f), CircleShape)
                            .clickable { tab = MuxyTab.TRANSFERS },
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(MuxyIcons.Bell, contentDescription = "Queue", tint = p.text, modifier = Modifier.size(19.dp))
                        if (hasActiveTransfers) {
                            Box(
                                modifier = Modifier
                                    .align(Alignment.TopEnd)
                                    .padding(8.dp)
                                    .size(8.dp)
                                    .clip(CircleShape)
                                    .background(p.accent)
                            )
                        }
                    }
                }

                if (statusText != null) {
                    Text(
                        text = statusText!!,
                        color = p.online,
                        fontSize = 12.sp,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 18.dp, vertical = 4.dp)
                            .clip(RoundedCornerShape(12.dp))
                            .background(p.card)
                            .padding(horizontal = 12.dp, vertical = 8.dp)
                    )
                }

                // Smooth animated tab content (Home renders edge-to-edge for peeking horizontal shelves)
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .padding(horizontal = if (tab == MuxyTab.HOME) 0.dp else 18.dp)
                ) {
                    AnimatedContent(
                        targetState = tab,
                        transitionSpec = {
                            if (animationsEnabled) {
                                fadeIn(tween(200)) togetherWith fadeOut(tween(150))
                            } else {
                                fadeIn(tween(0)) togetherWith fadeOut(tween(0))
                            }
                        },
                        label = "tabTransition"
                    ) { currentTab ->
                        when (currentTab) {
                            MuxyTab.HOME -> HomeScreen(
                                catalog = catalog,
                                peers = peers,
                                onSelectEntry = { selectedDetail = it },
                                onPlayEntry = { openEntry(it) },
                                onViewAllCategory = { filter ->
                                    libraryFilter = filter
                                    tab = MuxyTab.LIBRARY
                                },
                                onOpenFolders = { tab = MuxyTab.FOLDERS },
                                onOpenDevices = { tab = MuxyTab.DEVICES }
                            )

                            MuxyTab.LIBRARY -> LibraryScreen(
                                catalog = catalog,
                                activeFilter = libraryFilter,
                                onFilterChange = { libraryFilter = it },
                                onSelect = { selectedDetail = it }
                            )

                            MuxyTab.TRANSFERS -> TransfersScreen(
                                transfers = transfers,
                                onPause = { jobId ->
                                    MuxyTransferService.dispatchAction(context, MuxyTransferService.ACTION_PAUSE, jobId)
                                    reload()
                                },
                                onResume = { jobId ->
                                    MuxyTransferService.dispatchAction(context, MuxyTransferService.ACTION_RESUME, jobId)
                                    reload()
                                },
                                onCancel = { jobId ->
                                    MuxyTransferService.dispatchAction(context, MuxyTransferService.ACTION_CANCEL, jobId)
                                    reload()
                                },
                                onRemove = { jobId ->
                                    db.deleteTransferJob(jobId)
                                    reload()
                                }
                            )

                            MuxyTab.FOLDERS -> FoldersScreen(
                                folders = folders,
                                selectedCategory = selectedCategory,
                                onCategorySelected = { selectedCategory = it },
                                onAddFolder = { folderPicker.launch(null) },
                                onRemoveFolder = { id ->
                                    db.removeFolder(id)
                                    reload()
                                },
                                onRescanAll = {
                                    scope.launch {
                                        val total = withContext(Dispatchers.IO) {
                                            db.listFolders().sumOf { scanSafFolder(context, db, it) }
                                        }
                                        statusText = "Scan complete: $total video file(s)"
                                        reload()
                                    }
                                },
                                onFetchArtwork = {
                                    statusText = "Fetching posters & thumbnails..."
                                    scope.launch {
                                        val count = withContext(Dispatchers.IO) {
                                            MuxyMetadataEnricher.enrichCatalog(context, db)
                                        }
                                        statusText = "Updated artwork for $count item(s)"
                                        reload()
                                    }
                                }
                            )

                            MuxyTab.DEVICES -> MuxyDevicesScreen(
                                db = db,
                                selfFolders = folders,
                                catalog = catalog,
                                peers = peers,
                                pairingSession = pairingSession,
                                remoteAddress = remoteAddress,
                                remotePin = remotePin,
                                onRemoteAddressChange = { remoteAddress = it },
                                onRemotePinChange = { remotePin = it.filter(Char::isDigit).take(6) },
                                onScanQr = {
                                    qrScanner.launch(
                                        ScanOptions().apply {
                                            setDesiredBarcodeFormats(ScanOptions.QR_CODE)
                                            setPrompt("Scan the QR code shown on Muxy Desktop / Linux")
                                            setBeepEnabled(false)
                                            setCaptureActivity(PortraitCaptureActivity::class.java)
                                            setOrientationLocked(true)
                                        }
                                    )
                                },
                                onGeneratePin = {
                                    val pin = "%06d".format(SecureRandom().nextInt(1_000_000))
                                    val exp = System.currentTimeMillis() + 5 * 60 * 1000
                                    db.createPairPin(pin, exp)
                                    val addrs = MuxyPeerClient.localAddresses()
                                    val payload = JSONObject().apply {
                                        put("app", "muxy")
                                        put("v", MuxyDefaults.PROTOCOL_VERSION)
                                        put("deviceId", db.deviceId())
                                        put("deviceName", db.deviceName())
                                        put("pin", pin)
                                        put("addresses", JSONArray(addrs))
                                        put("port", MuxyDefaults.DEFAULT_PORT)
                                        put("expiresAtMs", exp)
                                    }.toString()
                                    pairingSession = PairingSession(pin, exp, addrs, MuxyDefaults.DEFAULT_PORT, payload)
                                },
                                onPairRemote = {
                                    scope.launch {
                                        val res = withContext(Dispatchers.IO) {
                                            MuxyPeerClient.pairWithRemote(db, remoteAddress, remotePin)
                                        }
                                        res.onSuccess {
                                            statusText = "Paired with ${it.name}"
                                            remoteAddress = ""
                                            remotePin = ""
                                            reload()
                                        }.onFailure {
                                            statusText = it.message ?: "Pairing failed"
                                        }
                                    }
                                },
                                onPingAll = {
                                    scope.launch {
                                        withContext(Dispatchers.IO) { MuxyPeerClient.syncAllPeers(db) }
                                        statusText = "Refreshed peer status"
                                        reload()
                                    }
                                },
                                onRemovePeer = { id ->
                                    db.removePeer(id)
                                    reload()
                                },
                                qrRenderer = { generateQrBitmap(it, 360) }
                            )
                        }
                    }
                }

                // Native-feel Bottom Navigation Bar with crisp vector icons (Ref #1)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(p.navBg.copy(alpha = 0.96f))
                        .border(width = 0.5.dp, color = Color.White.copy(alpha = 0.06f))
                        .navigationBarsPadding()
                        .padding(horizontal = 8.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.SpaceAround,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    MuxyTab.entries.forEach { item ->
                        val active = item == tab
                        val activeCount = if (item == MuxyTab.TRANSFERS) {
                            transfers.count { it.status == TransferStatus.RUNNING || it.status == TransferStatus.QUEUED }
                        } else 0
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                            modifier = Modifier
                                .clip(RoundedCornerShape(14.dp))
                                .clickable { tab = item }
                                .padding(horizontal = 12.dp, vertical = 4.dp)
                        ) {
                            Box {
                                Icon(
                                    imageVector = item.icon,
                                    contentDescription = item.label,
                                    tint = if (active) p.accent else p.muted.copy(alpha = 0.72f),
                                    modifier = Modifier.size(21.dp)
                                )
                                if (activeCount > 0) {
                                    Box(
                                        modifier = Modifier
                                            .align(Alignment.TopEnd)
                                            .size(8.dp)
                                            .clip(CircleShape)
                                            .background(p.online)
                                    )
                                }
                            }
                            Text(
                                text = item.label,
                                color = if (active) p.text else p.muted.copy(alpha = 0.72f),
                                fontSize = 10.sp,
                                fontWeight = if (active) FontWeight.Bold else FontWeight.Medium
                            )
                        }
                    }
                }
            }
        }
    }

    playingPair?.let { (entry, uri) ->
        MuxyPlayerOverlay(
            entry = entry,
            streamUri = uri,
            db = db,
            onClose = {
                playingPair = null
                reload()
            }
        )
    }
}

@Composable
private fun HomeScreen(
    catalog: List<CatalogEntry>,
    peers: List<PeerDevice>,
    onSelectEntry: (CatalogEntry) -> Unit,
    onPlayEntry: (CatalogEntry) -> Unit,
    onViewAllCategory: (String) -> Unit,
    onOpenFolders: () -> Unit,
    onOpenDevices: () -> Unit
) {
    val p = LocalMuxyPalette.current

    // First-run welcome card ONLY when unpaired AND catalog empty
    if (peers.isEmpty() && catalog.isEmpty()) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 18.dp, vertical = 20.dp),
            verticalArrangement = Arrangement.Center
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(28.dp))
                    .background(p.card)
                    .border(1.dp, Color.White.copy(alpha = 0.08f), RoundedCornerShape(28.dp))
                    .padding(24.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Text("WELCOME TO MUXY", color = p.accent, fontSize = 11.sp, fontWeight = FontWeight.Bold, letterSpacing = 1.2.sp)
                Text("Stream & Transfer Across Every Device", color = p.text, fontSize = 24.sp, fontWeight = FontWeight.ExtraBold, lineHeight = 30.sp)
                Text(
                    "Pair your PC / Linux device or add folders here. Downloads default to ${MuxyDefaults.DEFAULT_DOWNLOAD_FOLDER}.",
                    color = p.muted,
                    fontSize = 13.sp,
                    lineHeight = 19.sp
                )
                Spacer(modifier = Modifier.height(6.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Button(
                        onClick = onOpenDevices,
                        shape = CircleShape,
                        colors = ButtonDefaults.buttonColors(containerColor = p.accent, contentColor = p.accentInk),
                        modifier = Modifier.weight(1f).height(48.dp)
                    ) {
                        Text("Pair Device", fontSize = 13.sp, fontWeight = FontWeight.Bold)
                    }
                    OutlinedButton(
                        onClick = onOpenFolders,
                        shape = CircleShape,
                        modifier = Modifier.weight(1f).height(48.dp)
                    ) {
                        Text("Add Folders", color = p.text, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                    }
                }
            }
        }
        return
    }

    val continueWatching = remember(catalog) {
        catalog
            .filter { it.progress != null && !it.progress!!.watched && it.progress!!.positionMs > 5000L && it.progress!!.durationMs > 0L }
            .sortedByDescending { it.progress?.updatedAtMs ?: 0L }
            .take(12)
    }
    val recentlyAdded = remember(catalog) {
        catalog
            .sortedByDescending { maxOf(it.item.mtimeMs, it.item.updatedAtMs) }
            .take(16)
    }
    val categoryShelves = remember(catalog) {
        listOf(
            FolderCategory.MOVIES,
            FolderCategory.SERIES,
            FolderCategory.ANIME,
            FolderCategory.PERSONAL
        ).mapNotNull { cat ->
            val items = catalog.filter { it.item.category == cat }.take(16)
            if (items.isNotEmpty()) cat to items else null
        }
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(22.dp),
        contentPadding = PaddingValues(top = 6.dp, bottom = 24.dp)
    ) {
        // Continue Watching horizontal shelf (shown when there are in-progress items)
        if (continueWatching.isNotEmpty()) {
            item(key = "cw-section") {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    ShelfHeader(
                        title = "Continue Watching",
                        actionLabel = "View All",
                        onAction = { onViewAllCategory("All") }
                    )
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 18.dp),
                        horizontalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        items(continueWatching, key = { "cw-${it.item.id}" }) { entry ->
                            ContinueWatchingCard(
                                entry = entry,
                                onClick = { if (entry.online) onPlayEntry(entry) else onSelectEntry(entry) }
                            )
                        }
                    }
                }
            }
        }

        // Recently Added horizontal poster shelf
        if (recentlyAdded.isNotEmpty()) {
            item(key = "recent-section") {
                PosterShelfSection(
                    title = "Recently Added",
                    items = recentlyAdded,
                    onViewAll = { onViewAllCategory("All") },
                    onSelectEntry = onSelectEntry
                )
            }
        }

        // Category horizontal poster shelves (Movies, Series, Anime, Personal)
        items(categoryShelves, key = { "cat-${it.first.wire}" }) { (category, entries) ->
            PosterShelfSection(
                title = category.label,
                items = entries,
                onViewAll = { onViewAllCategory(category.label) },
                onSelectEntry = onSelectEntry
            )
        }

        // Compact Connected Devices row
        if (peers.isNotEmpty()) {
            item(key = "devices-section") {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    ShelfHeader(
                        title = "Devices",
                        actionLabel = "Manage",
                        onAction = onOpenDevices
                    )
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 18.dp),
                        horizontalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        items(peers, key = { "peer-${it.id}" }) { peer ->
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                modifier = Modifier
                                    .clip(RoundedCornerShape(14.dp))
                                    .background(p.surface)
                                    .border(0.5.dp, Color.White.copy(alpha = 0.08f), RoundedCornerShape(14.dp))
                                    .clickable(onClick = onOpenDevices)
                                    .padding(horizontal = 14.dp, vertical = 10.dp)
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(8.dp)
                                        .clip(CircleShape)
                                        .background(if (peer.online) p.online else p.offline)
                                )
                                Text(
                                    peer.name,
                                    color = p.text,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.Medium,
                                    maxLines = 1
                                )
                                Text(
                                    if (peer.online) "Online" else "Offline",
                                    color = if (peer.online) p.online else p.muted,
                                    fontSize = 11.sp
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ShelfHeader(
    title: String,
    actionLabel: String,
    onAction: () -> Unit
) {
    val p = LocalMuxyPalette.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 18.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            text = title,
            color = p.text,
            fontSize = 18.sp,
            fontWeight = FontWeight.Bold,
            letterSpacing = (-0.2).sp
        )
        Text(
            text = actionLabel,
            color = p.accent,
            fontSize = 13.sp,
            fontWeight = FontWeight.Medium,
            modifier = Modifier
                .clip(RoundedCornerShape(8.dp))
                .clickable(onClick = onAction)
                .padding(horizontal = 4.dp, vertical = 2.dp)
        )
    }
}

@Composable
private fun PosterShelfSection(
    title: String,
    items: List<CatalogEntry>,
    onViewAll: () -> Unit,
    onSelectEntry: (CatalogEntry) -> Unit
) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        ShelfHeader(
            title = title,
            actionLabel = "View All",
            onAction = onViewAll
        )
        LazyRow(
            contentPadding = PaddingValues(horizontal = 18.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            items(items, key = { "$title-${it.item.id}" }) { entry ->
                ShelfPosterCard(
                    entry = entry,
                    onClick = { onSelectEntry(entry) }
                )
            }
        }
    }
}

@Composable
private fun ShelfPosterCard(
    entry: CatalogEntry,
    onClick: () -> Unit
) {
    val p = LocalMuxyPalette.current
    val art = entry.item.posterUrl ?: entry.item.backdropUrl ?: entry.item.thumbnailUrl
    val prog = entry.progress

    Column(
        modifier = Modifier
            .width(118.dp)
            .clickable(onClick = onClick),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(7.dp)
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(0.67f)
                .clip(RoundedCornerShape(10.dp))
                .background(p.card)
                .border(0.5.dp, Color.White.copy(alpha = 0.08f), RoundedCornerShape(10.dp)),
            contentAlignment = Alignment.Center
        ) {
            if (!art.isNullOrBlank()) {
                MuxyArtworkImage(
                    url = art,
                    contentDescription = entry.item.title,
                    modifier = if (entry.online) Modifier.fillMaxSize()
                    else Modifier.fillMaxSize().alpha(0.42f).blur(6.dp)
                )
            } else {
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(Brush.verticalGradient(listOf(p.card, p.surface))),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = entry.item.title.take(1).uppercase(),
                        color = p.muted.copy(alpha = 0.6f),
                        fontSize = 28.sp,
                        fontWeight = FontWeight.Bold
                    )
                }
            }

            if (!entry.online) {
                Box(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(Color.Black.copy(alpha = 0.72f))
                        .padding(horizontal = 8.dp, vertical = 3.dp)
                ) {
                    Text("Offline", color = Color.White, fontSize = 9.sp, fontWeight = FontWeight.SemiBold)
                }
            }

            if (prog != null && prog.watched) {
                Box(
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .padding(6.dp)
                        .size(18.dp)
                        .clip(CircleShape)
                        .background(p.online),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(MuxyIcons.Check, contentDescription = "Watched", tint = p.bg, modifier = Modifier.size(11.dp))
                }
            } else if (prog != null && prog.durationMs > 0L && prog.positionMs > 5000L) {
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

        Text(
            text = entry.item.title,
            color = p.text,
            fontSize = 12.sp,
            fontWeight = FontWeight.Medium,
            lineHeight = 15.sp,
            textAlign = TextAlign.Center,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.fillMaxWidth()
        )
    }
}

@Composable
private fun ContinueWatchingCard(
    entry: CatalogEntry,
    onClick: () -> Unit
) {
    val p = LocalMuxyPalette.current
    val thumb = entry.item.backdropUrl ?: entry.item.thumbnailUrl ?: entry.item.posterUrl
    val prog = entry.progress!!
    val frac = (prog.positionMs.toFloat() / prog.durationMs.toFloat()).coerceIn(0f, 1f)

    Column(
        modifier = Modifier
            .width(220.dp)
            .clickable(onClick = onClick),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(16f / 9f)
                .clip(RoundedCornerShape(12.dp))
                .background(p.card)
                .border(0.5.dp, Color.White.copy(alpha = 0.08f), RoundedCornerShape(12.dp)),
            contentAlignment = Alignment.Center
        ) {
            if (!thumb.isNullOrBlank()) {
                MuxyArtworkImage(
                    url = thumb,
                    contentDescription = entry.item.title,
                    modifier = if (entry.online) Modifier.fillMaxSize()
                    else Modifier.fillMaxSize().alpha(0.42f).blur(5.dp)
                )
            }
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Brush.verticalGradient(0.4f to Color.Transparent, 1f to Color.Black.copy(alpha = 0.6f)))
            )
            Box(
                modifier = Modifier
                    .size(36.dp)
                    .clip(CircleShape)
                    .background(Color.Black.copy(alpha = 0.58f))
                    .border(1.dp, Color.White.copy(alpha = 0.35f), CircleShape),
                contentAlignment = Alignment.Center
            ) {
                Icon(MuxyIcons.Play, contentDescription = null, tint = Color.White, modifier = Modifier.size(16.dp))
            }
            if (!entry.online) {
                Text(
                    "Offline",
                    color = Color.White,
                    fontSize = 9.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .padding(8.dp)
                        .clip(CircleShape)
                        .background(Color.Black.copy(alpha = 0.72f))
                        .padding(horizontal = 7.dp, vertical = 2.dp)
                )
            }
            Box(
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .fillMaxWidth()
                    .height(3.5.dp)
                    .background(Color.White.copy(alpha = 0.22f))
            ) {
                Box(modifier = Modifier.fillMaxWidth(frac).height(3.5.dp).background(p.accent))
            }
        }
        Text(
            text = entry.item.title,
            color = p.text,
            fontSize = 13.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
        Text(
            text = "${MuxyStreamHelpers.formatDuration(prog.positionMs)} / ${MuxyStreamHelpers.formatDuration(prog.durationMs)} · ${entry.deviceName}",
            color = p.muted,
            fontSize = 11.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}

@Composable
private fun LibraryScreen(
    catalog: List<CatalogEntry>,
    activeFilter: String,
    onFilterChange: (String) -> Unit,
    onSelect: (CatalogEntry) -> Unit
) {
    val p = LocalMuxyPalette.current
    val filters = listOf("All", "Movies", "Series", "Anime", "Personal")
    val filtered = remember(catalog, activeFilter) {
        if (activeFilter == "All") catalog
        else catalog.filter { it.item.category.label.equals(activeFilter, ignoreCase = true) }
    }

    Column(modifier = Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            filters.forEach { f ->
                val active = f == activeFilter
                Text(
                    text = f,
                    color = if (active) p.accentInk else p.muted,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(if (active) p.accent else p.surface)
                        .clickable { onFilterChange(f) }
                        .padding(horizontal = 12.dp, vertical = 6.dp)
                )
            }
        }

        if (filtered.isEmpty()) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text("No items in this category yet.", color = p.muted, fontSize = 13.sp)
            }
            return@Column
        }

        LazyVerticalGrid(
            columns = GridCells.Fixed(2),
            verticalArrangement = Arrangement.spacedBy(14.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            contentPadding = PaddingValues(bottom = 16.dp)
        ) {
            items(filtered, key = { it.item.id }) { entry ->
                val art = entry.item.posterUrl ?: entry.item.thumbnailUrl
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { onSelect(entry) },
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .aspectRatio(0.68f)
                            .clip(RoundedCornerShape(18.dp))
                            .background(p.card)
                            .border(1.dp, Color.White.copy(alpha = 0.08f), RoundedCornerShape(18.dp)),
                        contentAlignment = Alignment.Center
                    ) {
                        if (!art.isNullOrBlank()) {
                            MuxyArtworkImage(
                                url = art,
                                contentDescription = entry.item.title,
                                modifier = if (entry.online) Modifier.fillMaxSize()
                                else Modifier.fillMaxSize().alpha(0.45f).blur(6.dp)
                            )
                        }
                        if (!entry.online) {
                            Text(
                                text = "Offline · ${entry.deviceName}",
                                color = Color.White,
                                fontSize = 10.sp,
                                fontWeight = FontWeight.Medium,
                                modifier = Modifier
                                    .clip(CircleShape)
                                    .background(Color.Black.copy(alpha = 0.72f))
                                    .padding(horizontal = 8.dp, vertical = 4.dp)
                            )
                        }
                        val prog = entry.progress
                        if (prog != null && prog.watched) {
                            Text(
                                text = "Watched",
                                color = p.bg,
                                fontSize = 9.sp,
                                fontWeight = FontWeight.Bold,
                                modifier = Modifier
                                    .align(Alignment.TopEnd)
                                    .padding(8.dp)
                                    .clip(CircleShape)
                                    .background(p.online)
                                    .padding(horizontal = 7.dp, vertical = 2.dp)
                            )
                        } else if (prog != null && prog.durationMs > 0L && prog.positionMs > 5000L) {
                            val frac = (prog.positionMs.toFloat() / prog.durationMs.toFloat()).coerceIn(0f, 1f)
                            Box(
                                modifier = Modifier
                                    .align(Alignment.BottomStart)
                                    .fillMaxWidth()
                                    .height(3.dp)
                                    .background(Color.Black.copy(alpha = 0.65f))
                            ) {
                                Box(modifier = Modifier.fillMaxWidth(frac).height(3.dp).background(p.accent))
                            }
                        }
                    }
                    Text(
                        text = entry.item.title,
                        color = p.text,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        text = "${entry.deviceName} · ${MuxyTitleCleaner.formatBytes(entry.item.sizeBytes)}",
                        color = p.muted,
                        fontSize = 11.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
        }
    }
}

@Composable
private fun TransfersScreen(
    transfers: List<TransferJob>,
    onPause: (String) -> Unit,
    onResume: (String) -> Unit,
    onCancel: (String) -> Unit,
    onRemove: (String) -> Unit
) {
    val p = LocalMuxyPalette.current
    if (transfers.isEmpty()) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text(
                "No transfers yet. Open any remote item to download to ${MuxyDefaults.DEFAULT_DOWNLOAD_FOLDER}.",
                color = p.muted,
                fontSize = 13.sp
            )
        }
        return
    }
    LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp), contentPadding = PaddingValues(bottom = 16.dp)) {
        items(transfers, key = { it.id }) { job ->
            val isUpload = job.direction == "upload"
            val pct = if (job.totalBytes > 0L) (job.downloadedBytes.toFloat() / job.totalBytes.toFloat()).coerceIn(0f, 1f) else if (job.status == TransferStatus.COMPLETED) 1f else 0f
            val isActive = job.status == TransferStatus.QUEUED || job.status == TransferStatus.RUNNING || job.status == TransferStatus.VERIFYING
            val canResume = !isUpload && (job.status == TransferStatus.PAUSED || job.status == TransferStatus.FAILED)
            val statusLabel = if (isUpload) "UPLOADING · ${job.status.wire.uppercase()}" else job.status.wire.uppercase()
            val peerLabel = if (isUpload) "To ${job.peerName}" else "From ${job.peerName}"
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .background(p.card)
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Text(job.title, color = p.text, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(
                    "$statusLabel · $peerLabel · ${job.concurrency}x · ${MuxyTitleCleaner.formatBytes(job.downloadedBytes)} / ${MuxyTitleCleaner.formatBytes(job.totalBytes)}",
                    color = if (isUpload) Color(0xFF7DD3FC) else p.muted,
                    fontSize = 11.sp
                )
                if (job.status == TransferStatus.RUNNING) {
                    val chunksPart = if (!isUpload && job.totalChunks > 0) " · ${job.completedChunks}/${job.totalChunks} chunks" else ""
                    Text(
                        "${MuxyTransferHelpers.formatSpeed(job.speedBps)} · ETA ${MuxyTransferHelpers.formatEta(job.etaSeconds)}$chunksPart",
                        color = p.online,
                        fontSize = 11.sp
                    )
                }
                if (job.error != null) {
                    Text(job.error, color = p.danger, fontSize = 11.sp)
                }
                LinearProgressIndicator(
                    progress = { pct },
                    color = if (job.status == TransferStatus.COMPLETED) p.online else if (isUpload) Color(0xFF38BDF8) else p.accent,
                    trackColor = p.bg,
                    modifier = Modifier.fillMaxWidth().height(6.dp).clip(CircleShape)
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (!isUpload && isActive) {
                        OutlinedButton(onClick = { onPause(job.id) }, shape = CircleShape) {
                            Text("Pause", color = p.text, fontSize = 11.sp)
                        }
                    }
                    if (canResume) {
                        Button(
                            onClick = { onResume(job.id) },
                            shape = CircleShape,
                            colors = ButtonDefaults.buttonColors(containerColor = p.accent, contentColor = p.accentInk)
                        ) {
                            Text("Resume", fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                        }
                    }
                    if (!isUpload && (isActive || canResume)) {
                        TextButton(onClick = { onCancel(job.id) }) {
                            Text("Cancel", color = p.danger, fontSize = 11.sp)
                        }
                    } else {
                        TextButton(onClick = { onRemove(job.id) }) {
                            Text("Remove", color = p.muted, fontSize = 11.sp)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun FoldersScreen(
    folders: List<SharedFolder>,
    selectedCategory: FolderCategory,
    onCategorySelected: (FolderCategory) -> Unit,
    onAddFolder: () -> Unit,
    onRemoveFolder: (String) -> Unit,
    onRescanAll: () -> Unit,
    onFetchArtwork: () -> Unit
) {
    val p = LocalMuxyPalette.current
    Column(modifier = Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(
            "Downloads default to ${MuxyDefaults.DEFAULT_DOWNLOAD_FOLDER}",
            color = p.muted,
            fontSize = 12.sp
        )
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            FolderCategory.entries.forEach { cat ->
                val active = cat == selectedCategory
                Text(
                    text = cat.label,
                    color = if (active) p.accentInk else p.text,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Medium,
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(if (active) p.accent else p.card)
                        .clickable { onCategorySelected(cat) }
                        .padding(horizontal = 12.dp, vertical = 6.dp)
                )
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Button(
                onClick = onAddFolder,
                shape = CircleShape,
                colors = ButtonDefaults.buttonColors(containerColor = p.accent, contentColor = p.accentInk),
                modifier = Modifier.weight(1f)
            ) {
                Text("Pick Folder", fontWeight = FontWeight.Bold)
            }
            OutlinedButton(onClick = onRescanAll, shape = CircleShape, modifier = Modifier.weight(1f)) {
                Text("Rescan", color = p.text)
            }
        }
        OutlinedButton(onClick = onFetchArtwork, shape = CircleShape, modifier = Modifier.fillMaxWidth()) {
            Text("Fetch Artwork & Thumbnails", color = p.text, fontSize = 12.sp)
        }

        LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp), contentPadding = PaddingValues(bottom = 16.dp)) {
            items(folders, key = { it.id }) { folder ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(18.dp))
                        .background(p.card)
                        .padding(14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(folder.label, color = p.text, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                        Text("${folder.category.label} · ${folder.itemCount} file(s)", color = p.muted, fontSize = 12.sp)
                    }
                    TextButton(onClick = { onRemoveFolder(folder.id) }) {
                        Text("Remove", color = p.danger, fontSize = 12.sp)
                    }
                }
            }
        }
    }
}
