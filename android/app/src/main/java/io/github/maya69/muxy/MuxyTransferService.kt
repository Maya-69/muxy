package io.github.maya69.muxy

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Environment
import android.os.IBinder
import android.provider.MediaStore
import androidx.core.app.NotificationCompat
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.cancel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.io.RandomAccessFile
import java.net.HttpURLConnection
import java.net.URL
import java.util.ArrayDeque
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong

class MuxyTransferService : Service() {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private lateinit var db: MuxyDb
    private val activeFlags = ConcurrentHashMap<String, JobFlags>()
    private val activeCount = AtomicInteger(0)

    private class JobFlags(
        val pause: AtomicBoolean = AtomicBoolean(false),
        val cancel: AtomicBoolean = AtomicBoolean(false)
    ) {
        fun stopped(): Boolean = pause.get() || cancel.get()
    }

    override fun onCreate() {
        super.onCreate()
        db = MuxyDb(this)
        db.recoverInterruptedTransfers()
        ensureChannel()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        startForeground(NOTIF_ID, buildNotification("Muxy Transfers", "Preparing background download...", 0, 100, true))
        val action = intent?.action ?: return START_NOT_STICKY
        val jobId = intent.getStringExtra(EXTRA_JOB_ID)

        when (action) {
            ACTION_START, ACTION_RESUME -> {
                if (jobId != null) {
                    launchJob(jobId)
                }
            }
            ACTION_PAUSE -> {
                if (jobId != null) {
                    activeFlags[jobId]?.pause?.set(true)
                    db.updateTransferStatus(jobId, TransferStatus.PAUSED, null)
                }
            }
            ACTION_CANCEL -> {
                if (jobId != null) {
                    activeFlags[jobId]?.cancel?.set(true)
                    db.getTransferJob(jobId)?.let { File(it.partPath).delete() }
                    db.updateTransferStatus(jobId, TransferStatus.CANCELLED, null)
                }
            }
        }
        return START_NOT_STICKY
    }

    private fun launchJob(jobId: String) {
        if (activeFlags.containsKey(jobId)) return
        val flags = JobFlags()
        activeFlags[jobId] = flags
        activeCount.incrementAndGet()

        scope.launch {
            try {
                runJob(jobId, flags)
            } catch (e: Exception) {
                if (flags.cancel.get()) {
                    db.getTransferJob(jobId)?.let { File(it.partPath).delete() }
                    db.updateTransferStatus(jobId, TransferStatus.CANCELLED, null)
                } else if (flags.pause.get()) {
                    db.updateTransferStatus(jobId, TransferStatus.PAUSED, null)
                } else {
                    db.updateTransferStatus(jobId, TransferStatus.FAILED, e.message ?: "Transfer failed")
                }
            } finally {
                activeFlags.remove(jobId)
                if (activeCount.decrementAndGet() <= 0) {
                    stopForeground(STOP_FOREGROUND_REMOVE)
                    stopSelf()
                }
            }
        }
    }

    private suspend fun runJob(jobId: String, flags: JobFlags) {
        val job = db.getTransferJob(jobId) ?: return
        val peer = db.findPeerById(job.peerId) ?: error("DEVICE_OFFLINE: Peer not paired.")
        val addr = peer.addresses.firstOrNull() ?: error("DEVICE_OFFLINE: No reachable address.")
        val base = MuxyPeerClient.normalizeBaseUrl(addr)

        db.updateTransferStatus(jobId, TransferStatus.RUNNING, null)

        var chunks = db.listTransferChunks(jobId)
        var totalBytes = job.totalBytes
        if (chunks.isEmpty()) {
            val manifestRaw = httpGetText(
                "$base/api/v1/transfer/manifest/${job.itemId}?chunkSize=${MuxyTransferHelpers.DEFAULT_CHUNK_SIZE}",
                peer.authToken
            )
            val manifest = MuxyTransferHelpers.parseManifest(manifestRaw)
            totalBytes = manifest.totalBytes
            db.saveTransferManifest(jobId, manifest.totalBytes, manifest.chunkSize, manifest.chunks)
            chunks = db.listTransferChunks(jobId)
        }

        val partFile = File(job.partPath)
        partFile.parentFile?.mkdirs()
        val raf = RandomAccessFile(partFile, "rw")
        raf.setLength(totalBytes)
        val fileMutex = Mutex()

        val pending = ArrayDeque(chunks.filter { !it.second }.map { it.first })
        val queueMutex = Mutex()
        val doneBytes = AtomicLong(chunks.filter { it.second }.sumOf { it.first.length })
        val doneCount = AtomicInteger(chunks.count { it.second })
        val sessionBytes = AtomicLong(0L)
        val startNs = System.nanoTime()
        val workerCount = job.concurrency.coerceIn(1, 8).coerceAtMost(pending.size.coerceAtLeast(1))
        val streamUrl = "$base/api/v1/stream/${job.itemId}"
        val totalChunks = chunks.size

        var firstError: Throwable? = null

        try {
            coroutineScope {
                (0 until workerCount).map {
                    async(Dispatchers.IO) {
                        while (!flags.stopped() && firstError == null) {
                            val chunk = queueMutex.withLock { pending.pollFirst() } ?: break
                            try {
                                val bytes = downloadAndVerifyChunk(streamUrl, peer.authToken, chunk, totalBytes, flags)
                                fileMutex.withLock {
                                    raf.seek(chunk.offset)
                                    raf.write(bytes)
                                }
                                val b = doneBytes.addAndGet(chunk.length)
                                val c = doneCount.incrementAndGet()
                                val sess = sessionBytes.addAndGet(chunk.length)
                                val elapsedSec = ((System.nanoTime() - startNs) / 1e9).coerceAtLeast(0.05)
                                val speed = (sess / elapsedSec).toLong()
                                val eta = if (speed > 0 && totalBytes > b) ((totalBytes - b) / speed) + 1 else 0L
                                db.markTransferChunkDone(jobId, chunk.index, c, b, speed, eta)
                                val pct = if (totalBytes > 0) ((b * 100L) / totalBytes).toInt() else 100
                                updateNotification(
                                    title = job.title,
                                    text = "$pct% · ${MuxyTransferHelpers.formatSpeed(speed)} · ETA ${MuxyTransferHelpers.formatEta(eta)}",
                                    progress = pct,
                                    jobId = jobId
                                )
                            } catch (t: Throwable) {
                                if (!flags.stopped() && firstError == null) {
                                    firstError = t
                                }
                                break
                            }
                        }
                    }
                }.awaitAll()
            }
        } finally {
            raf.fd.sync()
            raf.close()
        }

        if (flags.cancel.get()) {
            partFile.delete()
            db.updateTransferStatus(jobId, TransferStatus.CANCELLED, null)
            return
        }
        if (flags.pause.get()) {
            db.updateTransferStatus(jobId, TransferStatus.PAUSED, null)
            return
        }
        firstError?.let { throw it }

        db.updateTransferStatus(jobId, TransferStatus.VERIFYING, null)
        if (partFile.length() != totalBytes) {
            error("CHECKSUM_MISMATCH: Expected $totalBytes bytes, got ${partFile.length()}.")
        }

        val finalDest = exportToDownloadsMuxy(this@MuxyTransferService, partFile, job.fileName)
        partFile.delete()
        db.markTransferCompleted(jobId, finalDest)
        val nm = getSystemService(NotificationManager::class.java)
        nm.notify(
            (NOTIF_ID + 100 + (jobId.hashCode() and 0xFF)),
            NotificationCompat.Builder(this@MuxyTransferService, CHANNEL_ID)
                .setContentTitle("Downloaded ${job.title}")
                .setContentText("Saved to ${MuxyDefaults.DEFAULT_DOWNLOAD_FOLDER}")
                .setSmallIcon(android.R.drawable.stat_sys_download_done)
                .setAutoCancel(true)
                .build()
        )
    }

    private fun downloadAndVerifyChunk(
        streamUrl: String,
        token: String,
        chunk: TransferChunkPlan,
        totalBytes: Long,
        flags: JobFlags
    ): ByteArray {
        val end = chunk.offset + chunk.length - 1
        var lastErr: Exception? = null
        for (attempt in 0 until 4) {
            if (flags.stopped()) throw InterruptedException("Stopped")
            var conn: HttpURLConnection? = null
            try {
                conn = (URL(streamUrl).openConnection() as HttpURLConnection).apply {
                    requestMethod = "GET"
                    connectTimeout = 5000
                    readTimeout = 30000
                    setRequestProperty("Authorization", "Bearer $token")
                    setRequestProperty("Range", "bytes=${chunk.offset}-$end")
                }
                val code = conn.responseCode
                if (code == 206 || (code == 200 && chunk.offset == 0L && chunk.length == totalBytes)) {
                    val data = conn.inputStream.use { it.readBytes() }
                    if (data.size.toLong() != chunk.length) {
                        throw IllegalStateException("Incomplete chunk ${chunk.index}: expected ${chunk.length}, got ${data.size}")
                    }
                    if (chunk.blake3 != null) {
                        val actual = MuxyBlake3.hashHex(data)
                        if (!actual.equals(chunk.blake3, ignoreCase = true)) {
                            throw IllegalStateException("CHECKSUM_MISMATCH: Chunk ${chunk.index} failed BLAKE3 check")
                        }
                    }
                    return data
                } else {
                    throw IllegalStateException("Peer returned HTTP $code for chunk ${chunk.index}")
                }
            } catch (e: Exception) {
                lastErr = e
                if (attempt < 3 && !flags.stopped()) {
                    Thread.sleep(250L shl attempt)
                }
            } finally {
                conn?.disconnect()
            }
        }
        throw lastErr ?: IllegalStateException("Chunk ${chunk.index} failed")
    }

    private fun httpGetText(url: String, token: String): String {
        val conn = (URL(url).openConnection() as HttpURLConnection).apply {
            requestMethod = "GET"
            connectTimeout = 5000
            readTimeout = 15000
            setRequestProperty("Authorization", "Bearer $token")
            setRequestProperty("Accept", "application/json")
        }
        val code = conn.responseCode
        val stream = if (code in 200..299) conn.inputStream else conn.errorStream
        val text = stream?.bufferedReader()?.use { it.readText() } ?: ""
        conn.disconnect()
        if (code !in 200..299) {
            error("Manifest request failed ($code): $text")
        }
        return text
    }

    private fun exportToDownloadsMuxy(context: Context, partFile: File, fileName: String): String {
        val safeName = MuxyTransferHelpers.sanitizeFileName(fileName)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val values = ContentValues().apply {
                put(MediaStore.Downloads.DISPLAY_NAME, safeName)
                put(MediaStore.Downloads.RELATIVE_PATH, "${Environment.DIRECTORY_DOWNLOADS}/muxy")
                put(MediaStore.Downloads.IS_PENDING, 1)
            }
            val resolver = context.contentResolver
            val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                ?: error("STORAGE_ERROR: Could not create MediaStore Downloads entry.")
            resolver.openOutputStream(uri)?.use { out ->
                FileInputStream(partFile).use { input ->
                    input.copyTo(out, bufferSize = 256 * 1024)
                }
            } ?: error("STORAGE_ERROR: Could not write to MediaStore output.")
            values.clear()
            values.put(MediaStore.Downloads.IS_PENDING, 0)
            resolver.update(uri, values, null, null)
            return "${MuxyDefaults.DEFAULT_DOWNLOAD_FOLDER}/$safeName"
        } else {
            @Suppress("DEPRECATION")
            val dir = File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "muxy")
            dir.mkdirs()
            val target = File(dir, safeName)
            FileInputStream(partFile).use { input ->
                FileOutputStream(target).use { out ->
                    input.copyTo(out, bufferSize = 256 * 1024)
                }
            }
            return target.absolutePath
        }
    }

    private fun ensureChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val ch = NotificationChannel(
                CHANNEL_ID,
                "Muxy Downloads",
                NotificationManager.IMPORTANCE_LOW
            )
            getSystemService(NotificationManager::class.java).createNotificationChannel(ch)
        }
    }

    private fun updateNotification(title: String, text: String, progress: Int, jobId: String) {
        val nm = getSystemService(NotificationManager::class.java)
        nm.notify(NOTIF_ID, buildNotification(title, text, progress, 100, false, jobId))
    }

    private fun buildNotification(
        title: String,
        text: String,
        progress: Int,
        max: Int,
        indeterminate: Boolean,
        jobId: String? = null
    ): Notification {
        val builder = NotificationCompat.Builder(this, CHANNEL_ID)
            .setContentTitle(title)
            .setContentText(text)
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setProgress(max, progress, indeterminate)

        if (jobId != null) {
            val pauseIntent = Intent(this, MuxyTransferService::class.java).apply {
                action = ACTION_PAUSE
                putExtra(EXTRA_JOB_ID, jobId)
            }
            val pausePi = PendingIntent.getService(
                this,
                jobId.hashCode(),
                pauseIntent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            )
            builder.addAction(android.R.drawable.ic_media_pause, "Pause", pausePi)
        }
        return builder.build()
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    companion object {
        private const val CHANNEL_ID = "muxy_transfers"
        private const val NOTIF_ID = 4783
        const val ACTION_START = "io.github.maya69.muxy.TRANSFER_START"
        const val ACTION_RESUME = "io.github.maya69.muxy.TRANSFER_RESUME"
        const val ACTION_PAUSE = "io.github.maya69.muxy.TRANSFER_PAUSE"
        const val ACTION_CANCEL = "io.github.maya69.muxy.TRANSFER_CANCEL"
        const val EXTRA_JOB_ID = "job_id"

        fun enqueueDownload(context: Context, db: MuxyDb, entry: CatalogEntry): Result<TransferJob> = runCatching {
            if (entry.isLocal) error("Already stored on this device.")
            val peer = db.findPeerById(entry.deviceId) ?: error("DEVICE_OFFLINE: Device not paired.")
            if (!peer.online) error("DEVICE_OFFLINE: ${peer.name} is offline.")
            val addr = peer.addresses.firstOrNull() ?: error("DEVICE_OFFLINE: No reachable address.")

            val rawName = entry.item.relativePath.replace('\\', '/').substringAfterLast('/')
            val fileName = MuxyTransferHelpers.sanitizeFileName(rawName.ifBlank { entry.item.title })
            val jobId = "tx-${UUID.randomUUID().toString().replace("-", "").take(12)}"
            val partDir = File(context.getExternalFilesDir("muxy-parts") ?: context.cacheDir, "")
            partDir.mkdirs()
            val partFile = File(partDir, "$jobId.$fileName.muxy-part")
            val now = System.currentTimeMillis()
            val job = TransferJob(
                id = jobId,
                itemId = entry.item.id,
                canonicalKey = entry.item.canonicalKey,
                peerId = peer.id,
                peerName = peer.name,
                fileName = fileName,
                title = entry.item.title,
                category = entry.item.category,
                destPath = "${MuxyDefaults.DEFAULT_DOWNLOAD_FOLDER}/$fileName",
                partPath = partFile.absolutePath,
                totalBytes = entry.item.sizeBytes.coerceAtLeast(0L),
                chunkSize = MuxyTransferHelpers.DEFAULT_CHUNK_SIZE,
                totalChunks = 0,
                completedChunks = 0,
                downloadedBytes = 0L,
                speedBps = 0L,
                etaSeconds = null,
                status = TransferStatus.QUEUED,
                error = null,
                createdAtMs = now,
                updatedAtMs = now,
                concurrency = MuxyTransferHelpers.adaptiveConcurrency(addr)
            )
            db.insertTransferJob(job)
            dispatchAction(context, ACTION_START, jobId)
            job
        }

        fun dispatchAction(context: Context, action: String, jobId: String) {
            val intent = Intent(context, MuxyTransferService::class.java).apply {
                this.action = action
                putExtra(EXTRA_JOB_ID, jobId)
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                context.startForegroundService(intent)
            } else {
                context.startService(intent)
            }
        }
    }
}
