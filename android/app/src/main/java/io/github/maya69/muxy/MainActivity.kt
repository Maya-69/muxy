package io.github.maya69.muxy

import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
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
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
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

private val Obsidian = Color(0xFF0F1215)
private val SlateSurface = Color(0xFF1B2228)
private val SlateCard = Color(0xFF232B32)
private val Ice = Color(0xFFE6EDF3)
private val MutedMeta = Color(0xFF8D98A5)
private val OnlineGreen = Color(0xFF4ADE80)
private val OfflineGray = Color(0xFF6B7280)

private val MuxyColors = darkColorScheme(
    primary = Ice,
    onPrimary = Obsidian,
    background = SlateSurface,
    onBackground = Ice,
    surface = SlateCard,
    onSurface = Ice,
)

private enum class MuxyTab(val label: String) {
    HOME("Home"),
    LIBRARY("Library"),
    TRANSFERS("Queue"),
    FOLDERS("Folders"),
    DEVICES("Devices")
}

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val db = MuxyDb(this)
        setContent {
            MaterialTheme(colorScheme = MuxyColors) {
                Surface(modifier = Modifier.fillMaxSize(), color = SlateSurface) {
                    MuxyApp(db = db)
                }
            }
        }
    }
}

private fun generateQrBitmap(content: String, size: Int = 420): Bitmap {
    val matrix = QRCodeWriter().encode(content, BarcodeFormat.QR_CODE, size, size)
    val bmp = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
    for (x in 0 until size) {
        for (y in 0 until size) {
            bmp.setPixel(x, y, if (matrix[x, y]) 0xFF0F1215.toInt() else 0xFFE6EDF3.toInt())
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
private fun MuxyApp(db: MuxyDb) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var tab by remember { mutableStateOf(MuxyTab.HOME) }
    var folders by remember { mutableStateOf(emptyList<SharedFolder>()) }
    var catalog by remember { mutableStateOf(emptyList<CatalogEntry>()) }
    var peers by remember { mutableStateOf(emptyList<PeerDevice>()) }
    var transfers by remember { mutableStateOf(emptyList<TransferJob>()) }
    var selectedDetail by remember { mutableStateOf<CatalogEntry?>(null) }
    var selectedCategory by remember { mutableStateOf(FolderCategory.MOVIES) }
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
            for (p in parts) {
                doc = doc?.findFile(p)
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
            if (!granted) {
                notifPermLauncher.launch(android.Manifest.permission.POST_NOTIFICATIONS)
            }
        }
        // Auto-start peer host server so paired desktop/Linux peers can immediately stream & download
        if (!MuxyHostService.isRunning) {
            MuxyHostService.startSafely(context)
        }
        reload()
        // Auto-sync peer online/offline state and catalog deltas every 5 seconds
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

    val hasActiveTransfers = transfers.any {
        it.status == TransferStatus.QUEUED || it.status == TransferStatus.RUNNING || it.status == TransferStatus.VERIFYING
    }
    LaunchedEffect(hasActiveTransfers, tab) {
        while (isActive && (hasActiveTransfers || tab == MuxyTab.TRANSFERS)) {
            transfers = MuxyTransferService.listMergedTransfers(db)
            delay(500L)
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Brush.verticalGradient(listOf(Color(0xFF182026), SlateSurface, Obsidian)))
            .statusBarsPadding()
            .navigationBarsPadding()
            .padding(top = 12.dp, bottom = 14.dp, start = 18.dp, end = 18.dp)
    ) {
        Column(modifier = Modifier.fillMaxSize().padding(bottom = 76.dp)) {
            // Header
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("muxy", color = Ice, fontSize = 24.sp, fontWeight = FontWeight.Bold)
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(SlateCard.copy(alpha = 0.9f))
                        .border(1.dp, Color.White.copy(alpha = 0.1f), CircleShape)
                        .padding(horizontal = 12.dp, vertical = 6.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .size(8.dp)
                            .clip(CircleShape)
                            .background(if (hostRunning) OnlineGreen else OfflineGray)
                    )
                    Text(
                        text = if (hostRunning) "Host Live" else "v${BuildConfig.VERSION_NAME}",
                        color = Ice,
                        fontSize = 11.sp
                    )
                }
            }

            if (statusText != null) {
                Spacer(modifier = Modifier.height(8.dp))
                Text(
                    text = statusText!!,
                    color = OnlineGreen,
                    fontSize = 12.sp,
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(12.dp))
                        .background(SlateCard)
                        .padding(horizontal = 12.dp, vertical = 8.dp)
                )
            }

            Spacer(modifier = Modifier.height(16.dp))

            when (tab) {
                MuxyTab.HOME -> HomeView(
                    featured = catalog.firstOrNull(),
                    peers = peers,
                    onWatchFeatured = { featured -> openEntry(featured) },
                    onDownloadFeatured = { featured -> startDownload(featured) },
                    onOpenFolders = { tab = MuxyTab.FOLDERS },
                    onOpenDevices = { tab = MuxyTab.DEVICES }
                )

                MuxyTab.LIBRARY -> LibraryView(
                    catalog = catalog,
                    onSelect = { entry -> selectedDetail = entry }
                )

                MuxyTab.TRANSFERS -> TransfersView(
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

                MuxyTab.FOLDERS -> FoldersView(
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

                MuxyTab.DEVICES -> DevicesView(
                    db = db,
                    peers = peers,
                    hostRunning = hostRunning,
                    pairingSession = pairingSession,
                    remoteAddress = remoteAddress,
                    remotePin = remotePin,
                    onRemoteAddressChange = { remoteAddress = it },
                    onRemotePinChange = { remotePin = it.filter(Char::isDigit).take(6) },
                    onToggleHost = {
                        val intent = Intent(context, MuxyHostService::class.java)
                        if (hostRunning) {
                            context.stopService(intent)
                            hostRunning = false
                            statusText = "Host service stopped"
                        } else {
                            if (MuxyHostService.startSafely(context)) {
                                hostRunning = true
                                statusText = "Host service started on port ${MuxyDefaults.DEFAULT_PORT}"
                            } else {
                                statusText = MuxyHostService.lastError ?: "Could not start host service"
                            }
                        }
                    },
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
                    }
                )
            }
        }

        // Floating bottom pill nav (Reference #1)
        Row(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .clip(CircleShape)
                .background(Ice)
                .padding(horizontal = 20.dp, vertical = 14.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            MuxyTab.entries.forEach { item ->
                val active = item == tab
                val badge = if (item == MuxyTab.TRANSFERS && hasActiveTransfers) {
                    " (${transfers.count { it.status == TransferStatus.RUNNING || it.status == TransferStatus.QUEUED }})"
                } else ""
                Text(
                    text = "${item.label}$badge",
                    color = if (active) Obsidian else SlateCard.copy(alpha = 0.55f),
                    fontSize = 12.sp,
                    fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                    modifier = Modifier.clickable { tab = item }
                )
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

    selectedDetail?.let { entry ->
        AlertDialog(
            onDismissRequest = { selectedDetail = null },
            containerColor = SlateCard,
            title = {
                Text(entry.item.title, color = Ice, fontSize = 16.sp, fontWeight = FontWeight.Bold, maxLines = 2)
            },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    val artUrl = entry.item.backdropUrl ?: entry.item.posterUrl ?: entry.item.thumbnailUrl
                    if (!artUrl.isNullOrBlank()) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(130.dp)
                                .clip(RoundedCornerShape(14.dp))
                        ) {
                            MuxyArtworkImage(
                                url = artUrl,
                                contentDescription = entry.item.title,
                                modifier = if (entry.online) Modifier.fillMaxSize()
                                else Modifier.fillMaxSize().alpha(0.45f).blur(6.dp)
                            )
                        }
                    }
                    Text(
                        "${if (entry.online) "Online" else "Offline"} · ${entry.deviceName}",
                        color = if (entry.online) OnlineGreen else MutedMeta,
                        fontSize = 12.sp
                    )
                    val metaSub = MuxyMetadataHelpers.formatSubtitle(entry.item)
                    if (metaSub.isNotBlank()) {
                        Text(metaSub, color = Ice.copy(alpha = 0.85f), fontSize = 11.sp)
                    }
                    Text(
                        "${MuxyTitleCleaner.formatBytes(entry.item.sizeBytes)} · ${(entry.item.container ?: "VIDEO").uppercase()}",
                        color = MutedMeta,
                        fontSize = 12.sp
                    )
                    entry.item.overview?.takeIf { it.isNotBlank() }?.let { ov ->
                        Text(
                            ov,
                            color = MutedMeta,
                            fontSize = 11.sp,
                            maxLines = 4,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                    if (!entry.isLocal) {
                        Text(
                            "Downloads save to ${MuxyDefaults.DEFAULT_DOWNLOAD_FOLDER} with chunked resume.",
                            color = MutedMeta,
                            fontSize = 11.sp
                        )
                    }
                }
            },
            confirmButton = {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (!entry.isLocal && entry.online) {
                        OutlinedButton(
                            onClick = {
                                selectedDetail = null
                                startDownload(entry)
                            },
                            shape = CircleShape
                        ) {
                            Text("Download", color = Ice, fontSize = 12.sp)
                        }
                    }
                    Button(
                        enabled = entry.online,
                        onClick = {
                            selectedDetail = null
                            openEntry(entry)
                        },
                        shape = CircleShape,
                        colors = ButtonDefaults.buttonColors(containerColor = Ice, contentColor = Obsidian)
                    ) {
                        Text(if (entry.online) "Watch" else "Offline", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                    }
                }
            },
            dismissButton = {
                TextButton(onClick = { selectedDetail = null }) {
                    Text("Close", color = MutedMeta, fontSize = 12.sp)
                }
            }
        )
    }
}

@Composable
private fun HomeView(
    featured: CatalogEntry?,
    peers: List<PeerDevice>,
    onWatchFeatured: (CatalogEntry) -> Unit,
    onDownloadFeatured: (CatalogEntry) -> Unit,
    onOpenFolders: () -> Unit,
    onOpenDevices: () -> Unit
) {
    // Only show onboarding welcome card when no device is paired AND nothing is indexed
    if (peers.isEmpty() && featured == null) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(32.dp))
                .background(Ice)
                .padding(20.dp)
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(250.dp)
                    .clip(RoundedCornerShape(24.dp))
                    .background(Brush.linearGradient(listOf(SlateCard, Color(0xFF2D3C49), Obsidian)))
                    .padding(20.dp),
                contentAlignment = Alignment.BottomStart
            ) {
                Column {
                    Text(
                        text = "WELCOME TO MUXY",
                        color = MutedMeta,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.SemiBold,
                        letterSpacing = 1.sp
                    )
                    Spacer(modifier = Modifier.height(6.dp))
                    Text(
                        text = "Ready to Stream & Share",
                        color = Ice,
                        fontSize = 24.sp,
                        fontWeight = FontWeight.Bold
                    )
                }
            }

            Spacer(modifier = Modifier.height(14.dp))

            Text(
                text = "Pair a PC/Linux device or add media folders. Downloads default to ${MuxyDefaults.DEFAULT_DOWNLOAD_FOLDER}.",
                color = SlateCard,
                fontSize = 13.sp,
                lineHeight = 19.sp
            )

            Spacer(modifier = Modifier.height(16.dp))

            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Button(
                    onClick = onOpenDevices,
                    shape = CircleShape,
                    colors = ButtonDefaults.buttonColors(containerColor = Obsidian, contentColor = Ice),
                    modifier = Modifier.weight(1f).height(48.dp)
                ) {
                    Text("Pair Device", fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                }
                OutlinedButton(
                    onClick = onOpenFolders,
                    shape = CircleShape,
                    modifier = Modifier.weight(1f).height(48.dp)
                ) {
                    Text("Add Folders", color = Obsidian, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                }
            }
        }
        return
    }

    // Clean Home state once paired / indexed
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        if (featured != null) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(28.dp))
                    .background(SlateCard)
                    .border(1.dp, Color.White.copy(alpha = 0.08f), RoundedCornerShape(28.dp))
                    .padding(18.dp)
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(210.dp)
                        .clip(RoundedCornerShape(20.dp))
                        .background(Brush.linearGradient(listOf(Color(0xFF2D3C49), Obsidian)))
                ) {
                    val featuredArt = featured.item.backdropUrl ?: featured.item.posterUrl ?: featured.item.thumbnailUrl
                    if (!featuredArt.isNullOrBlank()) {
                        MuxyArtworkImage(
                            url = featuredArt,
                            contentDescription = featured.item.title,
                            modifier = if (featured.online) Modifier.fillMaxSize()
                            else Modifier.fillMaxSize().alpha(0.4f).blur(6.dp)
                        )
                        Box(
                            modifier = Modifier
                                .fillMaxSize()
                                .background(
                                    Brush.verticalGradient(
                                        listOf(Color.Transparent, Obsidian.copy(alpha = 0.88f))
                                    )
                                )
                        )
                    }
                    Column(
                        modifier = Modifier
                            .align(Alignment.BottomStart)
                            .padding(16.dp)
                    ) {
                        Text(
                            text = if (featured.online) "ONLINE · ${featured.deviceName.uppercase()}"
                            else "OFFLINE · ${featured.deviceName.uppercase()}",
                            color = if (featured.online) OnlineGreen else MutedMeta,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            letterSpacing = 1.sp
                        )
                        Spacer(modifier = Modifier.height(4.dp))
                        Text(
                            text = featured.item.title,
                            color = Ice,
                            fontSize = 22.sp,
                            fontWeight = FontWeight.Bold,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis
                        )
                        val metaSub = MuxyMetadataHelpers.formatSubtitle(featured.item)
                        if (metaSub.isNotBlank()) {
                            Spacer(modifier = Modifier.height(2.dp))
                            Text(
                                text = metaSub,
                                color = Ice.copy(alpha = 0.8f),
                                fontSize = 11.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                }
                Spacer(modifier = Modifier.height(14.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Button(
                        onClick = { onWatchFeatured(featured) },
                        enabled = featured.online,
                        shape = CircleShape,
                        colors = ButtonDefaults.buttonColors(containerColor = Ice, contentColor = Obsidian),
                        modifier = Modifier.weight(1f).height(46.dp)
                    ) {
                        val label = if (!featured.online) "Offline"
                        else if (featured.progress != null && !featured.progress.watched && featured.progress.positionMs > 5000L)
                            "Resume ${MuxyStreamHelpers.formatDuration(featured.progress.positionMs)}"
                        else "Watch"
                        Text(label, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                    }
                    if (!featured.isLocal && featured.online) {
                        OutlinedButton(
                            onClick = { onDownloadFeatured(featured) },
                            shape = CircleShape,
                            modifier = Modifier.height(46.dp)
                        ) {
                            Text("Download", color = Ice, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                        }
                    }
                }
            }
        } else {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(24.dp))
                    .background(SlateCard)
                    .padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text("No media indexed yet", color = Ice, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
                Text(
                    "Add a folder on your paired device or here to start streaming.",
                    color = MutedMeta,
                    fontSize = 13.sp
                )
                OutlinedButton(onClick = onOpenFolders, shape = CircleShape) {
                    Text("Add Folders", color = Ice, fontSize = 12.sp)
                }
            }
        }

        // Compact live device status strip
        peers.forEach { peer ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .background(SlateCard)
                    .clickable { onOpenDevices() }
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(
                        modifier = Modifier
                            .size(9.dp)
                            .clip(CircleShape)
                            .background(if (peer.online) OnlineGreen else OfflineGray)
                    )
                    Spacer(modifier = Modifier.width(10.dp))
                    Text(peer.name, color = Ice, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                }
                Text(
                    text = if (peer.online) "Online" else "Offline",
                    color = if (peer.online) OnlineGreen else MutedMeta,
                    fontSize = 12.sp
                )
            }
        }
    }
}

@Composable
private fun LibraryView(
    catalog: List<CatalogEntry>,
    onSelect: (CatalogEntry) -> Unit
) {
    if (catalog.isEmpty()) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text(
                "No videos indexed yet. Add folders or pair a device.",
                color = MutedMeta,
                fontSize = 14.sp
            )
        }
        return
    }
    LazyVerticalGrid(
        columns = GridCells.Fixed(2),
        verticalArrangement = Arrangement.spacedBy(12.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        contentPadding = PaddingValues(bottom = 12.dp)
    ) {
        items(catalog, key = { it.item.id }) { entry ->
            Column(
                modifier = Modifier
                    .clip(RoundedCornerShape(20.dp))
                    .background(SlateCard)
                    .border(1.dp, Color.White.copy(alpha = 0.08f), RoundedCornerShape(20.dp))
                    .clickable { onSelect(entry) }
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(120.dp),
                    contentAlignment = Alignment.Center
                ) {
                    val bgMod = if (entry.online) {
                        Modifier.fillMaxSize()
                    } else {
                        Modifier.fillMaxSize().alpha(0.45f).blur(6.dp)
                    }
                    Box(
                        modifier = bgMod.background(
                            if (entry.online) Brush.linearGradient(listOf(Color(0xFF2B3945), Obsidian))
                            else Brush.linearGradient(listOf(Color(0xFF3A3D40), Color(0xFF1A1C1E)))
                        )
                    )
                    val cardArt = entry.item.posterUrl ?: entry.item.thumbnailUrl
                    if (!cardArt.isNullOrBlank()) {
                        MuxyArtworkImage(
                            url = cardArt,
                            contentDescription = entry.item.title,
                            modifier = bgMod
                        )
                    }
                    if (!entry.online) {
                        Text(
                            text = "Offline · ${entry.deviceName}",
                            color = Ice,
                            fontSize = 10.sp,
                            fontWeight = FontWeight.Medium,
                            modifier = Modifier
                                .clip(CircleShape)
                                .background(Obsidian.copy(alpha = 0.85f))
                                .padding(horizontal = 8.dp, vertical = 4.dp)
                        )
                    }
                    val prog = entry.progress
                    if (prog != null && prog.watched) {
                        Text(
                            text = "Watched",
                            color = Obsidian,
                            fontSize = 9.sp,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier
                                .align(Alignment.TopEnd)
                                .padding(8.dp)
                                .clip(CircleShape)
                                .background(OnlineGreen)
                                .padding(horizontal = 6.dp, vertical = 2.dp)
                        )
                    } else if (prog != null && prog.durationMs > 0L && prog.positionMs > 5000L) {
                        val frac = (prog.positionMs.toFloat() / prog.durationMs.toFloat()).coerceIn(0f, 1f)
                        Box(
                            modifier = Modifier
                                .align(Alignment.BottomStart)
                                .fillMaxWidth()
                                .height(3.dp)
                                .background(Color.Black.copy(alpha = 0.6f))
                        ) {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth(frac)
                                    .height(3.dp)
                                    .background(Ice)
                            )
                        }
                    }
                }
                Column(modifier = Modifier.padding(12.dp)) {
                    Text(
                        text = entry.item.title,
                        color = Ice,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Spacer(modifier = Modifier.height(2.dp))
                    Text(
                        text = "${entry.deviceName} · ${MuxyTitleCleaner.formatBytes(entry.item.sizeBytes)}",
                        color = MutedMeta,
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
private fun TransfersView(
    transfers: List<TransferJob>,
    onPause: (String) -> Unit,
    onResume: (String) -> Unit,
    onCancel: (String) -> Unit,
    onRemove: (String) -> Unit
) {
    if (transfers.isEmpty()) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text(
                "No transfers yet. Tap any remote item in Library to download to ${MuxyDefaults.DEFAULT_DOWNLOAD_FOLDER}.",
                color = MutedMeta,
                fontSize = 13.sp
            )
        }
        return
    }
    LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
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
                    .background(SlateCard)
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(job.title, color = Ice, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(
                            "$statusLabel · $peerLabel · ${job.concurrency}x · ${MuxyTitleCleaner.formatBytes(job.downloadedBytes)} / ${MuxyTitleCleaner.formatBytes(job.totalBytes)}",
                            color = if (isUpload) Color(0xFF7DD3FC) else MutedMeta,
                            fontSize = 11.sp
                        )
                        if (job.status == TransferStatus.RUNNING) {
                            val chunksPart = if (!isUpload && job.totalChunks > 0) " · ${job.completedChunks}/${job.totalChunks} chunks" else ""
                            Text(
                                "${MuxyTransferHelpers.formatSpeed(job.speedBps)} · ETA ${MuxyTransferHelpers.formatEta(job.etaSeconds)}$chunksPart",
                                color = OnlineGreen,
                                fontSize = 11.sp
                            )
                        }
                        if (job.error != null) {
                            Text(job.error, color = Color(0xFFFCA5A5), fontSize = 11.sp)
                        }
                    }
                }
                LinearProgressIndicator(
                    progress = { pct },
                    color = if (job.status == TransferStatus.COMPLETED) OnlineGreen else if (isUpload) Color(0xFF38BDF8) else Ice,
                    trackColor = Obsidian,
                    modifier = Modifier.fillMaxWidth().height(6.dp).clip(CircleShape)
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (!isUpload && isActive) {
                        OutlinedButton(onClick = { onPause(job.id) }, shape = CircleShape) {
                            Text("Pause", color = Ice, fontSize = 11.sp)
                        }
                    }
                    if (canResume) {
                        Button(
                            onClick = { onResume(job.id) },
                            shape = CircleShape,
                            colors = ButtonDefaults.buttonColors(containerColor = Ice, contentColor = Obsidian)
                        ) {
                            Text("Resume", fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                        }
                    }
                    if (!isUpload && (isActive || canResume)) {
                        TextButton(onClick = { onCancel(job.id) }) {
                            Text("Cancel", color = Color(0xFFFCA5A5), fontSize = 11.sp)
                        }
                    } else {
                        TextButton(onClick = { onRemove(job.id) }) {
                            Text("Remove", color = MutedMeta, fontSize = 11.sp)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun FoldersView(
    folders: List<SharedFolder>,
    selectedCategory: FolderCategory,
    onCategorySelected: (FolderCategory) -> Unit,
    onAddFolder: () -> Unit,
    onRemoveFolder: (String) -> Unit,
    onRescanAll: () -> Unit,
    onFetchArtwork: () -> Unit
) {
    Column(modifier = Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(
            "Downloads default to ${MuxyDefaults.DEFAULT_DOWNLOAD_FOLDER}",
            color = MutedMeta,
            fontSize = 12.sp
        )
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            FolderCategory.entries.forEach { cat ->
                val active = cat == selectedCategory
                Text(
                    text = cat.label,
                    color = if (active) Obsidian else Ice,
                    fontSize = 12.sp,
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(if (active) Ice else SlateCard)
                        .clickable { onCategorySelected(cat) }
                        .padding(horizontal = 12.dp, vertical = 6.dp)
                )
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Button(
                onClick = onAddFolder,
                shape = CircleShape,
                colors = ButtonDefaults.buttonColors(containerColor = Ice, contentColor = Obsidian),
                modifier = Modifier.weight(1f)
            ) {
                Text("Pick Folder", fontWeight = FontWeight.SemiBold)
            }
            OutlinedButton(
                onClick = onRescanAll,
                shape = CircleShape,
                modifier = Modifier.weight(1f)
            ) {
                Text("Rescan", color = Ice)
            }
        }
        OutlinedButton(
            onClick = onFetchArtwork,
            shape = CircleShape,
            modifier = Modifier.fillMaxWidth()
        ) {
            Text("Fetch Artwork & Thumbnails", color = Ice, fontSize = 12.sp)
        }

        LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            items(folders, key = { it.id }) { folder ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(18.dp))
                        .background(SlateCard)
                        .padding(14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(folder.label, color = Ice, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                        Text(
                            "${folder.category.label} · ${folder.itemCount} file(s)",
                            color = MutedMeta,
                            fontSize = 12.sp
                        )
                    }
                    TextButton(onClick = { onRemoveFolder(folder.id) }) {
                        Text("Remove", color = Color(0xFFFCA5A5), fontSize = 12.sp)
                    }
                }
            }
        }
    }
}

@Composable
private fun DevicesView(
    db: MuxyDb,
    peers: List<PeerDevice>,
    hostRunning: Boolean,
    pairingSession: PairingSession?,
    remoteAddress: String,
    remotePin: String,
    onRemoteAddressChange: (String) -> Unit,
    onRemotePinChange: (String) -> Unit,
    onToggleHost: () -> Unit,
    onScanQr: () -> Unit,
    onGeneratePin: () -> Unit,
    onPairRemote: () -> Unit,
    onPingAll: () -> Unit,
    onRemovePeer: (String) -> Unit
) {
    val fieldColors = OutlinedTextFieldDefaults.colors(
        focusedBorderColor = Ice,
        unfocusedBorderColor = Color.White.copy(alpha = 0.2f),
        focusedTextColor = Ice,
        unfocusedTextColor = Ice
    )

    LazyColumn(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(
                    onClick = onScanQr,
                    shape = CircleShape,
                    colors = ButtonDefaults.buttonColors(containerColor = Ice, contentColor = Obsidian),
                    modifier = Modifier.fillMaxWidth().height(48.dp)
                ) {
                    Text("Scan QR from PC / Linux", fontSize = 14.sp, fontWeight = FontWeight.Bold)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(
                        onClick = onToggleHost,
                        shape = CircleShape,
                        modifier = Modifier.weight(1f)
                    ) {
                        Text(if (hostRunning) "Stop Host" else "Start Host", color = Ice, fontSize = 12.sp)
                    }
                    OutlinedButton(
                        onClick = onGeneratePin,
                        shape = CircleShape,
                        modifier = Modifier.weight(1f)
                    ) {
                        Text("Show QR / PIN", color = Ice, fontSize = 12.sp)
                    }
                    OutlinedButton(onClick = onPingAll, shape = CircleShape) {
                        Text("Ping", color = Ice, fontSize = 12.sp)
                    }
                }
            }
        }

        if (pairingSession != null) {
            item {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(24.dp))
                        .background(SlateCard)
                        .padding(16.dp),
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    val bmp = remember(pairingSession.qrPayload) {
                        generateQrBitmap(pairingSession.qrPayload, 360)
                    }
                    Image(
                        bitmap = bmp.asImageBitmap(),
                        contentDescription = "Muxy pairing QR code",
                        modifier = Modifier.size(160.dp).clip(RoundedCornerShape(12.dp))
                    )
                    Spacer(modifier = Modifier.height(10.dp))
                    Text(
                        text = pairingSession.pin,
                        color = Ice,
                        fontSize = 28.sp,
                        fontFamily = FontFamily.Monospace,
                        fontWeight = FontWeight.Bold,
                        letterSpacing = 6.sp
                    )
                    Text(
                        text = pairingSession.addresses.joinToString(" · ").ifEmpty { "Port ${pairingSession.port}" },
                        color = MutedMeta,
                        fontSize = 11.sp
                    )
                }
            }
        }

        item {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(20.dp))
                    .background(SlateCard)
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Text("Pair With PC / Linux", color = Ice, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                OutlinedTextField(
                    value = remoteAddress,
                    onValueChange = onRemoteAddressChange,
                    placeholder = { Text("100.x.x.x:47820", color = MutedMeta) },
                    singleLine = true,
                    colors = fieldColors,
                    modifier = Modifier.fillMaxWidth()
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    OutlinedTextField(
                        value = remotePin,
                        onValueChange = onRemotePinChange,
                        placeholder = { Text("6-digit PIN", color = MutedMeta) },
                        singleLine = true,
                        colors = fieldColors,
                        modifier = Modifier.weight(1f)
                    )
                    Button(
                        onClick = onPairRemote,
                        enabled = remoteAddress.isNotBlank() && remotePin.length == 6,
                        shape = CircleShape,
                        colors = ButtonDefaults.buttonColors(containerColor = Ice, contentColor = Obsidian)
                    ) {
                        Text("Pair", fontWeight = FontWeight.SemiBold)
                    }
                }
                Text(
                    "This device: ${db.deviceName()} · ${MuxyPeerClient.localAddresses().firstOrNull() ?: "No LAN/Tailscale IP"}",
                    color = MutedMeta,
                    fontSize = 11.sp
                )
            }
        }

        items(peers, key = { it.id }) { peer ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .background(SlateCard)
                    .padding(14.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(
                        modifier = Modifier
                            .size(10.dp)
                            .clip(CircleShape)
                            .background(if (peer.online) OnlineGreen else OfflineGray)
                    )
                    Spacer(modifier = Modifier.width(10.dp))
                    Column {
                        Text(peer.name, color = Ice, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                        Text(
                            "${if (peer.online) "Online" else "Offline"} · ${peer.addresses.firstOrNull() ?: "No address"}",
                            color = MutedMeta,
                            fontSize = 11.sp
                        )
                    }
                }
                TextButton(onClick = { onRemovePeer(peer.id) }) {
                    Text("Unpair", color = Color(0xFFFCA5A5), fontSize = 12.sp)
                }
            }
        }
    }
}
