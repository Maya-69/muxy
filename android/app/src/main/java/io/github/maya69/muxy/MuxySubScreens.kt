package io.github.maya69.muxy

import android.graphics.Bitmap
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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Clean native Devices screen matching Desktop:
 * - Shows ONLY paired devices (plus This Phone)
 * - Single "+ Add Device" button opens all pairing options (Scan QR / Show QR / Manual IP+PIN)
 * - Clicking any device opens its Detail view with linked folders, Ping, and 2-step removal confirmation
 */
@Composable
fun MuxyDevicesScreen(
    db: MuxyDb,
    selfFolders: List<SharedFolder>,
    catalog: List<CatalogEntry>,
    peers: List<PeerDevice>,
    pairingSession: PairingSession?,
    remoteAddress: String,
    remotePin: String,
    onRemoteAddressChange: (String) -> Unit,
    onRemotePinChange: (String) -> Unit,
    onScanQr: () -> Unit,
    onGeneratePin: () -> Unit,
    onPairRemote: () -> Unit,
    onPingAll: () -> Unit,
    onRemovePeer: (String) -> Unit,
    qrRenderer: (String) -> Bitmap
) {
    val p = LocalMuxyPalette.current
    var selectedPeerId by remember { mutableStateOf<String?>(null) }
    var showAddDialog by remember { mutableStateOf(false) }
    var addTab by remember { mutableStateOf("scan") }
    var confirmRemoveStep by remember { mutableIntStateOf(0) }
    var peerFolders by remember { mutableStateOf<List<SharedFolder>>(emptyList()) }
    var folderStatus by remember { mutableStateOf<String?>(null) }

    val isSelfSelected = selectedPeerId == "__self__"
    val selectedPeer = if (!isSelfSelected && selectedPeerId != null) {
        peers.firstOrNull { it.id == selectedPeerId }
    } else null

    LaunchedEffect(selectedPeer?.id, selectedPeer?.online) {
        confirmRemoveStep = 0
        folderStatus = null
        if (selectedPeer == null) {
            peerFolders = emptyList()
            return@LaunchedEffect
        }
        if (!selectedPeer.online) {
            peerFolders = emptyList()
            folderStatus = "Device is offline."
            return@LaunchedEffect
        }
        folderStatus = "Loading linked folders..."
        val res = withContext(Dispatchers.IO) { MuxyPeerClient.fetchPeerFolders(selectedPeer) }
        res.onSuccess {
            peerFolders = it
            folderStatus = null
        }.onFailure {
            peerFolders = emptyList()
            folderStatus = it.message ?: "Could not load folders."
        }
    }

    // DETAIL VIEW for a selected device
    if (isSelfSelected || selectedPeer != null) {
        val devName = if (isSelfSelected) "${db.deviceName()} (You)" else selectedPeer!!.name
        val devOnline = if (isSelfSelected) true else selectedPeer!!.online
        val devAddr = if (isSelfSelected) {
            MuxyPeerClient.localAddresses().firstOrNull() ?: "Port ${MuxyDefaults.DEFAULT_PORT}"
        } else {
            selectedPeer!!.addresses.joinToString(" · ").ifEmpty { "No address" }
        }
        val items = if (isSelfSelected) catalog.filter { it.isLocal }
        else catalog.filter { it.deviceId == selectedPeer!!.id }
        val foldersToShow = if (isSelfSelected) selfFolders else peerFolders
        val totalSize = items.sumOf { it.item.sizeBytes }

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            verticalArrangement = Arrangement.spacedBy(12.dp),
            contentPadding = PaddingValues(bottom = 20.dp)
        ) {
            item {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(p.card)
                            .clickable { selectedPeerId = null }
                            .padding(horizontal = 14.dp, vertical = 8.dp)
                    ) {
                        Icon(MuxyIcons.Back, contentDescription = "Back", tint = p.text, modifier = Modifier.size(16.dp))
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("All Devices", color = p.text, fontSize = 12.sp, fontWeight = FontWeight.Medium)
                    }

                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Box(
                            modifier = Modifier
                                .size(38.dp)
                                .clip(CircleShape)
                                .background(p.card)
                                .clickable { onPingAll() },
                            contentAlignment = Alignment.Center
                        ) {
                            Icon(MuxyIcons.Refresh, contentDescription = "Ping", tint = p.text, modifier = Modifier.size(17.dp))
                        }
                        if (selectedPeer != null) {
                            Box(
                                modifier = Modifier
                                    .size(38.dp)
                                    .clip(CircleShape)
                                    .background(Color(0x33EF4444))
                                    .clickable { confirmRemoveStep = 1 },
                                contentAlignment = Alignment.Center
                            ) {
                                Icon(MuxyIcons.Trash, contentDescription = "Remove", tint = p.danger, modifier = Modifier.size(17.dp))
                            }
                        }
                    }
                }
            }

            item {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(22.dp))
                        .background(p.card)
                        .border(1.dp, Color.White.copy(alpha = 0.08f), RoundedCornerShape(22.dp))
                        .padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(devName, color = p.text, fontSize = 18.sp, fontWeight = FontWeight.Bold)
                            Text(devAddr, color = p.muted, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(5.dp),
                            modifier = Modifier
                                .clip(CircleShape)
                                .background((if (devOnline) p.online else p.offline).copy(alpha = 0.16f))
                                .padding(horizontal = 10.dp, vertical = 5.dp)
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(7.dp)
                                    .clip(CircleShape)
                                    .background(if (devOnline) p.online else p.offline)
                            )
                            Text(
                                if (devOnline) "Online" else "Offline",
                                color = if (devOnline) p.online else p.muted,
                                fontSize = 11.sp,
                                fontWeight = FontWeight.SemiBold
                            )
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(18.dp)) {
                        Column {
                            Text("${items.size}", color = p.text, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                            Text("Items", color = p.muted, fontSize = 11.sp)
                        }
                        Column {
                            Text(MuxyTitleCleaner.formatBytes(totalSize), color = p.text, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                            Text("Total Size", color = p.muted, fontSize = 11.sp)
                        }
                    }
                }
            }

            item {
                Text("Linked Folders", color = p.text, fontSize = 15.sp, fontWeight = FontWeight.Bold)
            }

            if (folderStatus != null) {
                item {
                    Text(folderStatus!!, color = p.muted, fontSize = 12.sp)
                }
            } else if (foldersToShow.isEmpty()) {
                item {
                    Text("No linked folders reported yet.", color = p.muted, fontSize = 12.sp)
                }
            } else {
                items(foldersToShow, key = { it.id }) { f ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(16.dp))
                            .background(p.surface)
                            .padding(14.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(f.label, color = p.text, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                            Text(
                                "${f.category.label} · ${f.itemCount} file(s)",
                                color = p.muted,
                                fontSize = 11.sp
                            )
                        }
                    }
                }
            }
        }

        // Double confirmation modal for removing paired device
        if (confirmRemoveStep > 0 && selectedPeer != null) {
            AlertDialog(
                onDismissRequest = { confirmRemoveStep = 0 },
                containerColor = p.card,
                title = {
                    Text(
                        if (confirmRemoveStep == 1) "Unpair ${selectedPeer.name}?" else "Final Confirmation",
                        color = p.text,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold
                    )
                },
                text = {
                    Text(
                        if (confirmRemoveStep == 1)
                            "This revokes access for \"${selectedPeer.name}\" and hides its remote items until paired again."
                        else
                            "Are you completely sure you want to permanently remove \"${selectedPeer.name}\"?",
                        color = p.muted,
                        fontSize = 13.sp
                    )
                },
                confirmButton = {
                    Button(
                        onClick = {
                            if (confirmRemoveStep == 1) {
                                confirmRemoveStep = 2
                            } else {
                                val id = selectedPeer.id
                                confirmRemoveStep = 0
                                selectedPeerId = null
                                onRemovePeer(id)
                            }
                        },
                        shape = CircleShape,
                        colors = ButtonDefaults.buttonColors(containerColor = Color(0xFFDC2626), contentColor = Color.White)
                    ) {
                        Text(if (confirmRemoveStep == 1) "Yes, Continue" else "Remove Device", fontSize = 12.sp, fontWeight = FontWeight.Bold)
                    }
                },
                dismissButton = {
                    TextButton(onClick = { confirmRemoveStep = 0 }) {
                        Text("Cancel", color = p.muted, fontSize = 12.sp)
                    }
                }
            )
        }
        return
    }

    // CLEAN PAIRED DEVICES LIST
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(12.dp),
        contentPadding = PaddingValues(bottom = 20.dp)
    ) {
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column {
                    Text("Devices", color = p.text, fontSize = 22.sp, fontWeight = FontWeight.Bold)
                    Text("Tap a device for folders & status", color = p.muted, fontSize = 12.sp)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Box(
                        modifier = Modifier
                            .size(40.dp)
                            .clip(CircleShape)
                            .background(p.card)
                            .clickable { onPingAll() },
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(MuxyIcons.Refresh, contentDescription = "Ping All", tint = p.text, modifier = Modifier.size(18.dp))
                    }
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                        modifier = Modifier
                            .height(40.dp)
                            .clip(CircleShape)
                            .background(p.accent)
                            .clickable {
                                addTab = "scan"
                                showAddDialog = true
                            }
                            .padding(horizontal = 14.dp)
                    ) {
                        Icon(MuxyIcons.Plus, contentDescription = null, tint = p.accentInk, modifier = Modifier.size(16.dp))
                        Text("Add", color = p.accentInk, fontSize = 13.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }
        }

        // Self card
        item {
            val localCount = catalog.count { it.isLocal }
            DeviceRowCard(
                name = "${db.deviceName()} (You)",
                subtitle = MuxyPeerClient.localAddresses().firstOrNull() ?: "Port ${MuxyDefaults.DEFAULT_PORT}",
                meta = "${selfFolders.size} folder(s) · $localCount item(s)",
                online = true,
                onClick = { selectedPeerId = "__self__" }
            )
        }

        items(peers, key = { it.id }) { peer ->
            val count = catalog.count { it.deviceId == peer.id }
            DeviceRowCard(
                name = peer.name,
                subtitle = peer.addresses.firstOrNull() ?: "No address",
                meta = "$count item(s)",
                online = peer.online,
                onClick = { selectedPeerId = peer.id }
            )
        }

        if (peers.isEmpty()) {
            item {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(20.dp))
                        .background(p.surface)
                        .border(1.dp, Color.White.copy(alpha = 0.08f), RoundedCornerShape(20.dp))
                        .clickable {
                            addTab = "scan"
                            showAddDialog = true
                        }
                        .padding(24.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text("+ Tap to pair your PC or Linux device", color = p.muted, fontSize = 13.sp)
                }
            }
        }
    }

    // ADD DEVICE MODAL (All pairing modes cleanly tucked inside!)
    if (showAddDialog) {
        val fieldColors = OutlinedTextFieldDefaults.colors(
            focusedBorderColor = p.accent,
            unfocusedBorderColor = Color.White.copy(alpha = 0.2f),
            focusedTextColor = p.text,
            unfocusedTextColor = p.text
        )
        AlertDialog(
            onDismissRequest = { showAddDialog = false },
            containerColor = p.card,
            title = {
                Text("Add Device", color = p.text, fontSize = 18.sp, fontWeight = FontWeight.Bold)
            },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(CircleShape)
                            .background(p.bg)
                            .padding(4.dp),
                        horizontalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        listOf("scan" to "Scan", "qr" to "My QR", "manual" to "IP + PIN").forEach { (id, label) ->
                            val active = addTab == id
                            Box(
                                modifier = Modifier
                                    .weight(1f)
                                    .clip(CircleShape)
                                    .background(if (active) p.accent else Color.Transparent)
                                    .clickable {
                                        addTab = id
                                        if (id == "qr" && pairingSession == null) onGeneratePin()
                                    }
                                    .padding(vertical = 8.dp),
                                contentAlignment = Alignment.Center
                            ) {
                                Text(
                                    label,
                                    color = if (active) p.accentInk else p.muted,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.SemiBold
                                )
                            }
                        }
                    }

                    when (addTab) {
                        "scan" -> {
                            Column(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(10.dp)
                            ) {
                                Text(
                                    "Open Muxy on PC / Linux → Devices → Add Device, then scan its QR code.",
                                    color = p.muted,
                                    fontSize = 12.sp
                                )
                                Button(
                                    onClick = {
                                        showAddDialog = false
                                        onScanQr()
                                    },
                                    shape = CircleShape,
                                    colors = ButtonDefaults.buttonColors(containerColor = p.accent, contentColor = p.accentInk),
                                    modifier = Modifier.fillMaxWidth().height(48.dp)
                                ) {
                                    Icon(MuxyIcons.Qr, contentDescription = null, modifier = Modifier.size(18.dp))
                                    Spacer(modifier = Modifier.width(8.dp))
                                    Text("Open Camera Scanner", fontSize = 13.sp, fontWeight = FontWeight.Bold)
                                }
                            }
                        }

                        "qr" -> {
                            Column(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(8.dp)
                            ) {
                                if (pairingSession != null) {
                                    val bmp = remember(pairingSession.qrPayload) { qrRenderer(pairingSession.qrPayload) }
                                    Image(
                                        bitmap = bmp.asImageBitmap(),
                                        contentDescription = "Pairing QR",
                                        modifier = Modifier.size(150.dp).clip(RoundedCornerShape(12.dp))
                                    )
                                    Text(
                                        pairingSession.pin,
                                        color = p.accent,
                                        fontSize = 24.sp,
                                        fontFamily = FontFamily.Monospace,
                                        fontWeight = FontWeight.Bold,
                                        letterSpacing = 5.sp
                                    )
                                    Text(
                                        pairingSession.addresses.joinToString(" · ").ifEmpty { "Port ${pairingSession.port}" },
                                        color = p.muted,
                                        fontSize = 10.sp
                                    )
                                } else {
                                    Text("Generating QR code...", color = p.muted, fontSize = 12.sp)
                                }
                                OutlinedButton(onClick = onGeneratePin, shape = CircleShape) {
                                    Text("Refresh Code", color = p.text, fontSize = 11.sp)
                                }
                            }
                        }

                        "manual" -> {
                            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                OutlinedTextField(
                                    value = remoteAddress,
                                    onValueChange = onRemoteAddressChange,
                                    placeholder = { Text("100.x.x.x:47820", color = p.muted) },
                                    singleLine = true,
                                    colors = fieldColors,
                                    modifier = Modifier.fillMaxWidth()
                                )
                                OutlinedTextField(
                                    value = remotePin,
                                    onValueChange = onRemotePinChange,
                                    placeholder = { Text("6-digit PIN", color = p.muted) },
                                    singleLine = true,
                                    colors = fieldColors,
                                    modifier = Modifier.fillMaxWidth()
                                )
                                Button(
                                    onClick = {
                                        showAddDialog = false
                                        onPairRemote()
                                    },
                                    enabled = remoteAddress.isNotBlank() && remotePin.length == 6,
                                    shape = CircleShape,
                                    colors = ButtonDefaults.buttonColors(containerColor = p.accent, contentColor = p.accentInk),
                                    modifier = Modifier.fillMaxWidth().height(46.dp)
                                ) {
                                    Text("Pair Device", fontWeight = FontWeight.Bold)
                                }
                            }
                        }
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { showAddDialog = false }) {
                    Text("Close", color = p.muted)
                }
            }
        )
    }
}

@Composable
private fun DeviceRowCard(
    name: String,
    subtitle: String,
    meta: String,
    online: Boolean,
    onClick: () -> Unit
) {
    val p = LocalMuxyPalette.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(20.dp))
            .background(p.card)
            .border(1.dp, if (online) p.online.copy(alpha = 0.2f) else Color.White.copy(alpha = 0.06f), RoundedCornerShape(20.dp))
            .clickable(onClick = onClick)
            .padding(16.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
            Box(
                modifier = Modifier
                    .size(42.dp)
                    .clip(RoundedCornerShape(14.dp))
                    .background(p.bg),
                contentAlignment = Alignment.Center
            ) {
                Icon(MuxyIcons.Devices, contentDescription = null, tint = if (online) p.accent else p.muted, modifier = Modifier.size(20.dp))
            }
            Spacer(modifier = Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(name, color = p.text, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(subtitle, color = p.muted, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(meta, color = p.text.copy(alpha = 0.65f), fontSize = 10.sp)
            }
        }
        Box(
            modifier = Modifier
                .size(10.dp)
                .clip(CircleShape)
                .background(if (online) p.online else p.offline)
        )
    }
}

/**
 * Organized native Android Settings screen (Appearance, Metadata, Playback & Host).
 * Default theme is Obsidian Ice; user selection persists in SharedPreferences.
 */
@Composable
fun MuxySettingsScreen(
    currentThemeId: String,
    animationsEnabled: Boolean,
    hostRunning: Boolean,
    tmdbConfigured: Boolean,
    onSelectTheme: (String) -> Unit,
    onToggleAnimations: (Boolean) -> Unit,
    onToggleHost: () -> Unit,
    onFetchArtwork: () -> Unit,
    onBack: () -> Unit
) {
    val p = LocalMuxyPalette.current
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(p.bg)
            .statusBarsPadding()
            .navigationBarsPadding()
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(horizontal = 18.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            item {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .size(40.dp)
                            .clip(CircleShape)
                            .background(p.card)
                            .clickable(onClick = onBack),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(MuxyIcons.Back, contentDescription = "Back", tint = p.text, modifier = Modifier.size(20.dp))
                    }
                    Column {
                        Text("Settings", color = p.text, fontSize = 22.sp, fontWeight = FontWeight.Bold)
                        Text("Appearance, artwork & peer host", color = p.muted, fontSize = 12.sp)
                    }
                }
            }

            // Appearance Section
            item {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(22.dp))
                        .background(p.surface)
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    Text("Appearance", color = p.text, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                    Text("Default is Obsidian Ice. Your choice saves locally.", color = p.muted, fontSize = 11.sp)

                    MUXY_THEMES.forEach { theme ->
                        val active = theme.id == currentThemeId
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(16.dp))
                                .background(if (active) p.card else p.bg.copy(alpha = 0.55f))
                                .border(
                                    width = if (active) 1.5.dp else 1.dp,
                                    color = if (active) theme.accent else Color.White.copy(alpha = 0.06f),
                                    shape = RoundedCornerShape(16.dp)
                                )
                                .clickable { onSelectTheme(theme.id) }
                                .padding(horizontal = 14.dp, vertical = 12.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Column {
                                Text(theme.name, color = p.text, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                                Text(theme.tagline, color = p.muted, fontSize = 11.sp)
                            }
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                Box(modifier = Modifier.size(16.dp).clip(CircleShape).background(theme.bg).border(1.dp, Color.White.copy(alpha = 0.2f), CircleShape))
                                Box(modifier = Modifier.size(16.dp).clip(CircleShape).background(theme.accent))
                                if (active) {
                                    Box(
                                        modifier = Modifier.size(20.dp).clip(CircleShape).background(theme.accent),
                                        contentAlignment = Alignment.Center
                                    ) {
                                        Icon(MuxyIcons.Check, contentDescription = null, tint = theme.accentInk, modifier = Modifier.size(12.dp))
                                    }
                                }
                            }
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column {
                            Text("Smooth Animations", color = p.text, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                            Text("Pager scale & screen transitions", color = p.muted, fontSize = 11.sp)
                        }
                        Switch(
                            checked = animationsEnabled,
                            onCheckedChange = onToggleAnimations,
                            colors = SwitchDefaults.colors(
                                checkedThumbColor = p.accentInk,
                                checkedTrackColor = p.accent
                            )
                        )
                    }
                }
            }

            // Metadata Section
            item {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(22.dp))
                        .background(p.surface)
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Text("Metadata & Artwork", color = p.text, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                    Text(
                        if (tmdbConfigured) "TMDB key active (synced from paired PC or local). AniList needs no key."
                        else "AniList works with no key. Pair with a PC that has a TMDB key to auto-share movie posters.",
                        color = p.muted,
                        fontSize = 12.sp
                    )
                    Button(
                        onClick = onFetchArtwork,
                        shape = CircleShape,
                        colors = ButtonDefaults.buttonColors(containerColor = p.accent, contentColor = p.accentInk),
                        modifier = Modifier.fillMaxWidth().height(46.dp)
                    ) {
                        Text("Fetch Artwork & Thumbnails", fontSize = 13.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }

            // Host & Storage Section
            item {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(22.dp))
                        .background(p.surface)
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Text("Peer Host & Playback", color = p.text, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                if (hostRunning) "Host Service Live" else "Host Service Stopped",
                                color = if (hostRunning) p.online else p.muted,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.SemiBold
                            )
                            Text("Port ${MuxyDefaults.DEFAULT_PORT} · Downloads: ${MuxyDefaults.DEFAULT_DOWNLOAD_FOLDER}", color = p.muted, fontSize = 11.sp)
                        }
                        OutlinedButton(onClick = onToggleHost, shape = CircleShape) {
                            Text(if (hostRunning) "Stop" else "Start", color = p.text, fontSize = 12.sp)
                        }
                    }
                    Text("Player: Built-in libmpv (MKV / HEVC / dual audio / ASS subtitles)", color = p.muted, fontSize = 11.sp)
                    Text("Version: v${BuildConfig.VERSION_NAME}", color = p.muted, fontSize = 11.sp)
                }
            }

            // Advanced Settings (Warning + Save Path Subfolder + Reset to Defaults — Bugs #3 & #11)
            item {
                val ctx = androidx.compose.ui.platform.LocalContext.current
                val prefs = remember { ctx.getSharedPreferences("muxy_advanced", android.content.Context.MODE_PRIVATE) }
                var saveSubfolder by remember { mutableStateOf(prefs.getString("download_subfolder", "muxy") ?: "muxy") }
                var maxStreams by remember { mutableStateOf(prefs.getInt("transfer_streams", 4).toString()) }
                var autoPlayNext by remember { mutableStateOf(prefs.getBoolean("auto_play_next", true)) }
                var advMsg by remember { mutableStateOf<String?>(null) }

                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(22.dp))
                        .background(p.surface)
                        .border(1.dp, Color(0x55F59E0B), RoundedCornerShape(22.dp))
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Text("Advanced Options", color = Color(0xFFFCD34D), fontSize = 15.sp, fontWeight = FontWeight.Bold)
                    Text(
                        "Changing these settings may break transfers or playback. Use Reset to Defaults if anything goes wrong.",
                        color = p.muted,
                        fontSize = 11.sp
                    )
                    OutlinedTextField(
                        value = saveSubfolder,
                        onValueChange = { saveSubfolder = it },
                        label = { Text("Downloads Subfolder (Downloads/<name>)") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth()
                    )
                    OutlinedTextField(
                        value = maxStreams,
                        onValueChange = { maxStreams = it.filter { ch -> ch.isDigit() }.take(2) },
                        label = { Text("Parallel Transfer Streams (1–8)") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth()
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text("Auto-play next episode", color = p.text, fontSize = 13.sp)
                        Switch(
                            checked = autoPlayNext,
                            onCheckedChange = { autoPlayNext = it },
                            colors = SwitchDefaults.colors(checkedThumbColor = p.accentInk, checkedTrackColor = p.accent)
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        OutlinedButton(
                            onClick = {
                                saveSubfolder = "muxy"
                                maxStreams = "4"
                                autoPlayNext = true
                                prefs.edit().clear().apply()
                                advMsg = "Reset to defaults."
                            },
                            shape = CircleShape,
                            modifier = Modifier.weight(1f)
                        ) {
                            Text("Reset Defaults", color = p.text, fontSize = 12.sp)
                        }
                        Button(
                            onClick = {
                                val streams = maxStreams.toIntOrNull()?.coerceIn(1, 8) ?: 4
                                val cleanFolder = saveSubfolder.trim().replace(Regex("[/\\\\:*?\"<>|]"), "").ifEmpty { "muxy" }
                                prefs.edit()
                                    .putString("download_subfolder", cleanFolder)
                                    .putInt("transfer_streams", streams)
                                    .putBoolean("auto_play_next", autoPlayNext)
                                    .apply()
                                saveSubfolder = cleanFolder
                                maxStreams = streams.toString()
                                advMsg = "Saved (Downloads/$cleanFolder · ${streams}x streams)."
                            },
                            shape = CircleShape,
                            colors = ButtonDefaults.buttonColors(containerColor = p.accent, contentColor = p.accentInk),
                            modifier = Modifier.weight(1f)
                        ) {
                            Text("Save", fontSize = 12.sp, fontWeight = FontWeight.Bold)
                        }
                    }
                    advMsg?.let { Text(it, color = p.online, fontSize = 11.sp) }
                }
            }
        }
    }
}
