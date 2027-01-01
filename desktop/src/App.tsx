import { useCallback, useEffect, useMemo, useState } from "react";
import { QRCodeSVG } from "qrcode.react";
import {
  ArrowDownToLine,
  CheckSquare,
  Film,
  FolderOpen,
  FolderPlus,
  HardDrive,
  Laptop,
  Pause,
  Play,
  QrCode,
  RefreshCw,
  Search,
  Settings,
  Share2,
  Smartphone,
  Sparkles,
  Square,
  Star,
  Trash2,
  Wifi,
  WifiOff,
  X,
} from "lucide-react";
import {
  formatBytes,
  formatDuration,
  formatEta,
  formatRelativeTime,
  formatSpeed,
  muxyApi,
} from "./lib/api";
import { FixMatchModal } from "./components/FixMatchModal";
import { MpvControllerBar } from "./components/MpvControllerBar";
import { VideoPlayerModal } from "./components/VideoPlayerModal";
import type {
  CatalogEntry,
  DeviceInfo,
  EnrichReport,
  FolderCategory,
  MpvState,
  MuxySettings,
  NodeStatus,
  PairingSession,
  PlaybackSource,
  ScanReport,
  SharedFolder,
  TransferJob,
} from "./types/muxy";

type NavTab =
  | "home"
  | "movies"
  | "series"
  | "anime"
  | "transfers"
  | "folders"
  | "devices"
  | "settings";

const NAV_ITEMS: { id: NavTab; label: string }[] = [
  { id: "home", label: "Home" },
  { id: "movies", label: "Movies" },
  { id: "series", label: "Series" },
  { id: "anime", label: "Anime" },
  { id: "transfers", label: "Transfers" },
  { id: "folders", label: "Folders" },
  { id: "devices", label: "Devices" },
  { id: "settings", label: "Settings" },
];

const CATEGORIES: { value: FolderCategory; label: string }[] = [
  { value: "movies", label: "Movies" },
  { value: "series", label: "Series" },
  { value: "anime", label: "Anime" },
  { value: "personal", label: "Personal / Custom" },
];

function PlatformIcon({ platform }: { platform: DeviceInfo["platform"] }) {
  if (platform === "android") return <Smartphone className="h-5 w-5" />;
  if (platform === "linux") return <HardDrive className="h-5 w-5" />;
  return <Laptop className="h-5 w-5" />;
}

export default function App() {
  const [activeTab, setActiveTab] = useState<NavTab>("home");
  const [search, setSearch] = useState("");
  const [status, setStatus] = useState<NodeStatus | null>(null);
  const [folders, setFolders] = useState<SharedFolder[]>([]);
  const [catalog, setCatalog] = useState<CatalogEntry[]>([]);
  const [peers, setPeers] = useState<DeviceInfo[]>([]);
  const [selected, setSelected] = useState<CatalogEntry | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [scanReport, setScanReport] = useState<ScanReport | null>(null);
  const [activePlayback, setActivePlayback] = useState<PlaybackSource | null>(null);
  const [mpvState, setMpvState] = useState<MpvState | null>(null);
  const [transfers, setTransfers] = useState<TransferJob[]>([]);
  const [selectedBatch, setSelectedBatch] = useState<Set<string>>(new Set());
  const [notice, setNotice] = useState<string | null>(null);
  const [settings, setSettings] = useState<MuxySettings | null>(null);
  const [tmdbKeyInput, setTmdbKeyInput] = useState("");
  const [enriching, setEnriching] = useState(false);
  const [enrichReport, setEnrichReport] = useState<EnrichReport | null>(null);
  const [fixMatchEntry, setFixMatchEntry] = useState<CatalogEntry | null>(null);

  // Add folder form state
  const [folderLabel, setFolderLabel] = useState("");
  const [folderPath, setFolderPath] = useState("");
  const [folderCategory, setFolderCategory] = useState<FolderCategory>("movies");

  // Pairing state
  const [pairing, setPairing] = useState<PairingSession | null>(null);
  const [remoteAddr, setRemoteAddr] = useState("");
  const [remotePin, setRemotePin] = useState("");
  const [pairNotice, setPairNotice] = useState<string | null>(null);

  const refreshAll = useCallback(async () => {
    if (!muxyApi.isTauri()) return;
    try {
      const [s, f, c, p, t, st] = await Promise.all([
        muxyApi.getNodeStatus(),
        muxyApi.listFolders(),
        muxyApi.listCatalog(),
        muxyApi.listPeers(),
        muxyApi.listTransfers(),
        muxyApi.getSettings(),
      ]);
      setStatus(s);
      setFolders(f);
      setCatalog(c);
      setPeers(p);
      setTransfers(t);
      setSettings(st);
      setSelected((prev) => {
        if (prev && c.some((item) => item.id === prev.id)) {
          return c.find((item) => item.id === prev.id) ?? prev;
        }
        return c[0] ?? null;
      });
      setError(null);
    } catch (err) {
      setError(String(err));
    }
  }, []);

  const activeTransferCount = useMemo(
    () =>
      transfers.filter(
        (t) =>
          t.status === "queued" ||
          t.status === "running" ||
          t.status === "verifying",
      ).length,
    [transfers],
  );

  useEffect(() => {
    refreshAll();
    const timer = window.setInterval(refreshAll, 3_000);
    return () => window.clearInterval(timer);
  }, [refreshAll]);

  useEffect(() => {
    if (activeTransferCount === 0 || !muxyApi.isTauri()) return;
    const fastTimer = window.setInterval(() => {
      muxyApi
        .listTransfers()
        .then(setTransfers)
        .catch(() => {});
    }, 500);
    return () => window.clearInterval(fastTimer);
  }, [activeTransferCount]);

  const filteredCatalog = useMemo(() => {
    const q = search.trim().toLowerCase();
    return catalog.filter((entry) => {
      if (
        (activeTab === "movies" ||
          activeTab === "series" ||
          activeTab === "anime") &&
        entry.category !== activeTab
      ) {
        return false;
      }
      if (!q) return true;
      return (
        entry.title.toLowerCase().includes(q) ||
        entry.relativePath.toLowerCase().includes(q) ||
        entry.deviceName.toLowerCase().includes(q)
      );
    });
  }, [activeTab, catalog, search]);

  const handleBrowseFolder = async () => {
    const picked = await muxyApi.pickFolder();
    if (picked) {
      setFolderPath(picked);
      if (!folderLabel.trim()) {
        const parts = picked.replace(/\\/g, "/").split("/");
        setFolderLabel(parts[parts.length - 1] || "");
      }
    }
  };

  const handleAddFolder = async () => {
    if (!folderPath.trim()) {
      setError("Pick or enter a valid folder path.");
      return;
    }
    setBusy(true);
    try {
      await muxyApi.addFolder(folderLabel, folderPath, folderCategory);
      setFolderLabel("");
      setFolderPath("");
      await refreshAll();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRemoveFolder = async (folderId: string) => {
    setBusy(true);
    try {
      await muxyApi.removeFolder(folderId);
      await refreshAll();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleScan = async () => {
    setBusy(true);
    setError(null);
    try {
      const report = await muxyApi.scanFolders();
      setScanReport(report);
      await refreshAll();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleEnrichMetadata = async (force = false) => {
    setEnriching(true);
    setError(null);
    try {
      const report = await muxyApi.enrichMetadata(force);
      setEnrichReport(report);
      setNotice(
        `Metadata updated: ${report.enriched} matched, ${report.thumbnails} thumbnail(s), ${report.skipped} skipped.`,
      );
      await refreshAll();
    } catch (err) {
      setError(String(err));
    } finally {
      setEnriching(false);
    }
  };

  const handleSaveTmdbKey = async () => {
    setBusy(true);
    setError(null);
    try {
      await muxyApi.setTmdbApiKey(tmdbKeyInput);
      setTmdbKeyInput("");
      setNotice("TMDB API key saved locally (never uploaded to Git).");
      await refreshAll();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleGeneratePin = async () => {
    setError(null);
    setPairNotice(null);
    try {
      const session = await muxyApi.createPairingSession();
      setPairing(session);
    } catch (err) {
      setError(String(err));
    }
  };

  const handlePairRemote = async () => {
    if (!remoteAddr.trim() || remotePin.trim().length !== 6) {
      setError("Enter the remote Tailscale/LAN address and 6-digit PIN.");
      return;
    }
    setBusy(true);
    setError(null);
    setPairNotice(null);
    try {
      const device = await muxyApi.pairWithPeer(remoteAddr, remotePin);
      setPairNotice(`Paired with ${device.name}.`);
      setRemoteAddr("");
      setRemotePin("");
      await refreshAll();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handlePingPeers = async () => {
    setBusy(true);
    try {
      const updated = await muxyApi.pingPeers();
      setPeers(updated);
      await refreshAll();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRemovePeer = async (peerId: string) => {
    setBusy(true);
    try {
      await muxyApi.removePeer(peerId);
      await refreshAll();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleWatch = async (entry: CatalogEntry) => {
    if (!entry.online) return;
    setError(null);
    try {
      // Prefer built-in mpv sidecar + JSON IPC (lossless Direct Play for MKV/HEVC/Opus/ASS!)
      const mpv = await muxyApi.mpvPlay(entry.id, entry.deviceId);
      setMpvState(mpv);
      setActivePlayback(null);
      setNotice(`Playing "${entry.title}" in mpv (GPU Direct Play · full audio/subtitle controls below).`);
    } catch {
      // Fallback cleanly to HTML5 + external VLC/ffplay launcher when mpv isn't installed
      try {
        const source = await muxyApi.getPlaybackSource(entry.id, entry.deviceId);
        setActivePlayback(source);
      } catch (err) {
        setError(String(err));
      }
    }
  };

  const handleDownload = async (entry: CatalogEntry) => {
    if (entry.isLocal || !entry.online) return;
    setError(null);
    try {
      await muxyApi.enqueueTransfer(entry.id, entry.deviceId);
      setNotice(`Queued "${entry.title}" for resumable download to Downloads/muxy.`);
      await refreshAll();
    } catch (err) {
      setError(String(err));
    }
  };

  const toggleBatchItem = (itemId: string) => {
    setSelectedBatch((prev) => {
      const next = new Set(prev);
      if (next.has(itemId)) next.delete(itemId);
      else next.add(itemId);
      return next;
    });
  };

  const handleDownloadBatch = async () => {
    const targets = catalog.filter(
      (entry) => selectedBatch.has(entry.id) && !entry.isLocal && entry.online,
    );
    if (targets.length === 0) return;
    setError(null);
    setBusy(true);
    try {
      let queued = 0;
      for (const entry of targets) {
        await muxyApi.enqueueTransfer(entry.id, entry.deviceId);
        queued++;
      }
      setSelectedBatch(new Set());
      setNotice(`Queued ${queued} file(s) for parallel download.`);
      setActiveTab("transfers");
      await refreshAll();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleTransferAction = async (
    jobId: string,
    action: "pause" | "resume" | "cancel" | "remove",
  ) => {
    setError(null);
    try {
      if (action === "pause") await muxyApi.pauseTransfer(jobId);
      else if (action === "resume") await muxyApi.resumeTransfer(jobId);
      else if (action === "cancel") await muxyApi.cancelTransfer(jobId);
      else await muxyApi.removeTransfer(jobId);
      await refreshAll();
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <div className="min-h-screen bg-obsidian text-ice">
      {/* Top Bar */}
      <header className="sticky top-0 z-20 flex flex-wrap items-center justify-between gap-4 border-b border-white/5 bg-obsidian/90 px-6 py-4 backdrop-blur-md">
        <div className="flex items-center gap-6">
          <span className="text-lg font-bold tracking-tight text-ice">muxy</span>
          <nav className="flex flex-wrap items-center gap-1">
            {NAV_ITEMS.map((item) => {
              const active = activeTab === item.id;
              return (
                <button
                  key={item.id}
                  onClick={() => setActiveTab(item.id)}
                  className={`rounded-full px-3.5 py-1.5 text-sm transition ${
                    active
                      ? "bg-ice font-medium text-obsidian"
                      : "text-mutedMeta hover:text-ice"
                  }`}
                >
                  {item.label}
                  {item.id === "transfers" && activeTransferCount > 0 && (
                    <span className="ml-1.5 inline-flex h-4 min-w-[16px] items-center justify-center rounded-full bg-online px-1 text-[10px] font-bold text-obsidian">
                      {activeTransferCount}
                    </span>
                  )}
                </button>
              );
            })}
          </nav>
        </div>

        <div className="flex items-center gap-3">
          <div className="flex items-center gap-2 rounded-full border border-white/10 bg-slateSurface px-3 py-1.5">
            <Search className="h-4 w-4 text-mutedMeta" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search library..."
              className="w-36 bg-transparent text-xs text-ice placeholder:text-mutedMeta focus:outline-none sm:w-48"
            />
          </div>
          <div className="flex items-center gap-2 rounded-full border border-white/10 bg-slateSurface px-3 py-1.5 text-xs">
            <span
              className={`h-2 w-2 rounded-full ${
                status?.tailscaleIp ? "bg-online" : "bg-offline"
              }`}
            />
            <span>
              {status?.tailscaleIp
                ? status.tailscaleIp
                : status
                  ? `LAN :${status.listenPort}`
                  : "Preview"}
            </span>
          </div>
        </div>
      </header>

      <main className="mx-auto max-w-7xl space-y-8 px-6 py-6">
        {error && (
          <div className="flex items-center justify-between rounded-2xl border border-red-400/30 bg-red-950/40 px-4 py-3 text-sm text-red-200">
            <span>{error}</span>
            <button
              onClick={() => setError(null)}
              className="text-xs text-red-300 underline"
            >
              Dismiss
            </button>
          </div>
        )}

        {notice && (
          <div className="flex items-center justify-between rounded-2xl border border-online/30 bg-online/10 px-4 py-3 text-sm text-online">
            <span>{notice}</span>
            <button
              onClick={() => setNotice(null)}
              className="text-xs underline"
            >
              Dismiss
            </button>
          </div>
        )}

        {/* TRANSFERS TAB */}
        {activeTab === "transfers" && (
          <div className="space-y-6">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h1 className="text-2xl font-bold">Transfers</h1>
                <p className="text-sm text-mutedMeta">
                  Powered by built-in <strong>aria2c</strong> with session crash-resume & live sender/receiver status. Destination:{" "}
                  <span className="text-ice">{status?.downloadDir ?? "Downloads/muxy"}</span>
                </p>
              </div>
              <button
                onClick={() => void refreshAll()}
                className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-slateSurface px-4 py-2 text-sm text-ice hover:bg-white/10"
              >
                <RefreshCw className="h-4 w-4" />
                Refresh
              </button>
            </div>

            {transfers.length === 0 ? (
              <div className="rounded-3xl border border-dashed border-white/15 p-12 text-center">
                <ArrowDownToLine className="mx-auto mb-3 h-8 w-8 text-mutedMeta" />
                <p className="text-sm text-mutedMeta">
                  No transfers yet. Select any remote movie or episode and click{" "}
                  <strong>Download</strong> (or check multiple items for a batch queue).
                </p>
              </div>
            ) : (
              <div className="space-y-3">
                {transfers.map((job) => {
                  const pct =
                    job.totalBytes > 0
                      ? Math.min(100, (job.downloadedBytes / job.totalBytes) * 100)
                      : job.status === "completed"
                        ? 100
                        : 0;
                  const isUpload = job.direction === "upload";
                  const isActive =
                    job.status === "queued" ||
                    job.status === "running" ||
                    job.status === "verifying";
                  const canResume =
                    !isUpload &&
                    (job.status === "paused" || job.status === "failed");
                  return (
                    <div
                      key={job.id}
                      className="rounded-2xl border border-white/10 bg-slateCard p-4"
                    >
                      <div className="flex flex-wrap items-start justify-between gap-3">
                        <div className="min-w-0 flex-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="truncate text-sm font-semibold text-ice">
                              {job.title}
                            </span>
                            <span
                              className={`rounded-full px-2 py-0.5 text-[10px] font-medium uppercase tracking-wider ${
                                isUpload
                                  ? "bg-sky-400/20 text-sky-300"
                                  : "bg-white/10 text-mutedMeta"
                              }`}
                            >
                              {isUpload ? `uploading · ${job.status}` : job.status}
                            </span>
                            <span className="rounded-full bg-obsidian/70 px-2 py-0.5 text-[10px] font-mono text-mutedMeta">
                              {job.concurrency}x streams
                            </span>
                          </div>
                          <div className="mt-1 text-xs text-mutedMeta">
                            {isUpload ? `To ${job.peerName}` : `From ${job.peerName}`} ·{" "}
                            {formatBytes(job.downloadedBytes)} /{" "}
                            {formatBytes(job.totalBytes)}
                            {!isUpload && job.totalChunks > 0 &&
                              ` · ${job.completedChunks}/${job.totalChunks} chunks`}
                            {job.status === "running" &&
                              ` · ${formatSpeed(job.speedBps)} · ETA ${formatEta(job.etaSeconds)}`}
                          </div>
                          {job.error && (
                            <div className="mt-1 text-xs text-red-300">{job.error}</div>
                          )}
                        </div>
                        <div className="flex items-center gap-1.5">
                          {!isUpload && isActive && (
                            <button
                              onClick={() => void handleTransferAction(job.id, "pause")}
                              className="inline-flex items-center gap-1 rounded-full border border-white/15 px-3 py-1 text-xs text-ice hover:bg-white/10"
                            >
                              <Pause className="h-3.5 w-3.5" />
                              Pause
                            </button>
                          )}
                          {canResume && (
                            <button
                              onClick={() => void handleTransferAction(job.id, "resume")}
                              className="inline-flex items-center gap-1 rounded-full bg-ice px-3 py-1 text-xs font-semibold text-obsidian hover:bg-white"
                            >
                              <Play className="h-3.5 w-3.5 fill-current" />
                              Resume
                            </button>
                          )}
                          {!isUpload && (isActive || canResume) && (
                            <button
                              onClick={() => void handleTransferAction(job.id, "cancel")}
                              className="inline-flex items-center gap-1 rounded-full border border-red-400/20 px-3 py-1 text-xs text-red-300 hover:bg-red-950/40"
                            >
                              <X className="h-3.5 w-3.5" />
                              Cancel
                            </button>
                          )}
                          {(!isActive || isUpload) && (
                            <button
                              onClick={() => void handleTransferAction(job.id, "remove")}
                              className="inline-flex items-center gap-1 rounded-full border border-white/10 px-2.5 py-1 text-xs text-mutedMeta hover:text-ice"
                              title="Remove from list"
                            >
                              <Trash2 className="h-3.5 w-3.5" />
                            </button>
                          )}
                        </div>
                      </div>
                      <div className="mt-3 h-2 w-full overflow-hidden rounded-full bg-obsidian">
                        <div
                          className={`h-full transition-all duration-300 ${
                            job.status === "completed"
                              ? "bg-online"
                              : job.status === "failed" || job.status === "cancelled"
                                ? "bg-red-400"
                                : isUpload
                                  ? "bg-sky-400"
                                  : "bg-ice"
                          }`}
                          style={{ width: `${pct.toFixed(1)}%` }}
                        />
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        )}

        {/* DEVICES TAB */}
        {activeTab === "devices" && (
          <div className="space-y-6">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h1 className="text-2xl font-bold">Devices & Pairing</h1>
                <p className="text-sm text-mutedMeta">
                  Pair Windows, Linux, and Android once over LAN or Tailscale.
                </p>
              </div>
              <div className="flex gap-2">
                <button
                  onClick={handleGeneratePin}
                  className="inline-flex items-center gap-2 rounded-full bg-ice px-5 py-2 text-sm font-semibold text-obsidian hover:bg-white"
                >
                  <QrCode className="h-4 w-4" />
                  Show QR / PIN
                </button>
                <button
                  onClick={handlePingPeers}
                  disabled={busy}
                  className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-slateSurface px-4 py-2 text-sm text-ice hover:bg-white/10 disabled:opacity-50"
                >
                  <RefreshCw className="h-4 w-4" />
                  Refresh
                </button>
              </div>
            </div>

            {pairing && (
              <section className="grid gap-6 rounded-3xl border border-white/10 bg-slateCard p-6 md:grid-cols-[auto_1fr]">
                <div className="flex items-center justify-center rounded-2xl bg-ice p-4">
                  <QRCodeSVG value={pairing.qrPayload} size={172} />
                </div>
                <div className="space-y-3">
                  <div className="text-xs font-medium uppercase tracking-wider text-mutedMeta">
                    Active Pairing Code (expires in 5 min)
                  </div>
                  <div className="font-mono text-4xl font-bold tracking-[0.25em] text-ice">
                    {pairing.pin}
                  </div>
                  <div className="space-y-1 text-xs text-mutedMeta">
                    <div>
                      Addresses:{" "}
                      <span className="text-ice">
                        {pairing.addresses.join(" · ") || `127.0.0.1:${pairing.port}`}
                      </span>
                    </div>
                    <div>
                      Scan the QR code from Muxy Android, or enter the address
                      and 6-digit PIN on the other device.
                    </div>
                  </div>
                </div>
              </section>
            )}

            {/* Pair with remote peer */}
            <section className="rounded-3xl border border-white/10 bg-slateSurface p-5">
              <h2 className="mb-3 text-sm font-semibold">Pair With Another Device</h2>
              <div className="flex flex-col gap-3 sm:flex-row">
                <input
                  value={remoteAddr}
                  onChange={(e) => setRemoteAddr(e.target.value)}
                  placeholder="Tailscale or LAN IP (e.g. 100.x.x.x:47820)"
                  className="flex-1 rounded-full border border-white/10 bg-obsidian px-4 py-2 text-sm text-ice placeholder:text-mutedMeta focus:border-ice/40 focus:outline-none"
                />
                <input
                  value={remotePin}
                  onChange={(e) =>
                    setRemotePin(e.target.value.replace(/\D/g, "").slice(0, 6))
                  }
                  placeholder="6-digit PIN"
                  className="w-full rounded-full border border-white/10 bg-obsidian px-4 py-2 font-mono text-sm tracking-widest text-ice placeholder:text-mutedMeta focus:border-ice/40 focus:outline-none sm:w-40"
                />
                <button
                  onClick={handlePairRemote}
                  disabled={busy}
                  className="rounded-full bg-ice px-6 py-2 text-sm font-semibold text-obsidian hover:bg-white disabled:opacity-50"
                >
                  Pair
                </button>
              </div>
              {pairNotice && (
                <p className="mt-2 text-xs text-online">{pairNotice}</p>
              )}
            </section>

            {/* Peer list */}
            <div className="grid gap-3 md:grid-cols-2 lg:grid-cols-3">
              {/* Self card */}
              <div className="rounded-2xl border border-online/25 bg-slateCard/90 p-4">
                <div className="flex items-start justify-between">
                  <div className="flex items-center gap-3">
                    <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-obsidian text-ice">
                      <PlatformIcon platform={status?.platform ?? "windows"} />
                    </div>
                    <div>
                      <div className="text-sm font-semibold">
                        {status?.deviceName ?? "This PC"}{" "}
                        <span className="text-xs font-normal text-mutedMeta">
                          (You)
                        </span>
                      </div>
                      <div className="text-xs text-mutedMeta">
                        {status?.tailscaleIp
                          ? `Tailscale: ${status.tailscaleIp}:${status.listenPort}`
                          : `Port ${status?.listenPort ?? 47820}`}
                      </div>
                    </div>
                  </div>
                  <span className="inline-flex items-center gap-1 rounded-full bg-online/15 px-2 py-0.5 text-[11px] font-medium text-online">
                    <Wifi className="h-3 w-3" />
                    Online
                  </span>
                </div>
                <div className="mt-3 text-xs text-mutedMeta">
                  {status?.localItemCount ?? 0} indexed item(s) · Downloads:{" "}
                  <span className="text-ice/80">{status?.downloadDir ?? "Downloads/muxy"}</span>
                </div>
              </div>

              {peers.map((peer) => (
                <div
                  key={peer.id}
                  className="rounded-2xl border border-white/10 bg-slateCard/80 p-4"
                >
                  <div className="flex items-start justify-between">
                    <div className="flex items-center gap-3">
                      <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-obsidian text-mutedMeta">
                        <PlatformIcon platform={peer.platform} />
                      </div>
                      <div>
                        <div className="text-sm font-semibold">{peer.name}</div>
                        <div className="text-xs text-mutedMeta">
                          {peer.addresses[0] ?? "No address"}
                        </div>
                      </div>
                    </div>
                    <span
                      className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-medium ${
                        peer.online
                          ? "bg-online/15 text-online"
                          : "bg-offline/25 text-mutedMeta"
                      }`}
                    >
                      {peer.online ? (
                        <Wifi className="h-3 w-3" />
                      ) : (
                        <WifiOff className="h-3 w-3" />
                      )}
                      {peer.online ? "Online" : "Offline"}
                    </span>
                  </div>
                  <div className="mt-3 flex items-center justify-between text-xs text-mutedMeta">
                    <span>Last seen {formatRelativeTime(peer.lastSeenMs)}</span>
                    <button
                      onClick={() => handleRemovePeer(peer.id)}
                      className="inline-flex items-center gap-1 text-red-300/80 hover:text-red-200"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                      Unpair
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* SETTINGS TAB */}
        {activeTab === "settings" && (
          <div className="space-y-6">
            <div>
              <h1 className="text-2xl font-bold">Settings</h1>
              <p className="text-sm text-mutedMeta">
                Local-only metadata API keys, thumbnails, and library tools. Keys never leave your device.
              </p>
            </div>

            <section className="space-y-4 rounded-3xl border border-white/10 bg-slateCard p-6">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <Settings className="h-5 w-5 text-ice" />
                  <h2 className="text-base font-semibold">Metadata & Artwork</h2>
                </div>
                <span
                  className={`rounded-full px-3 py-1 text-xs font-medium ${
                    settings?.tmdbConfigured
                      ? "bg-online/15 text-online"
                      : "bg-amber-500/15 text-amber-300"
                  }`}
                >
                  {settings?.tmdbConfigured
                    ? `TMDB Key Active (${settings.tmdbSource})`
                    : "TMDB Key Required for Movies / Series"}
                </span>
              </div>

              <p className="text-xs leading-relaxed text-mutedMeta">
                <strong>Anime (AniList GraphQL)</strong> fetches posters, banners, ratings, and overviews with{" "}
                <strong>zero API key</strong>. For <strong>Movies & Series</strong>, add your free{" "}
                <span className="text-ice">TMDB v3 API key</span> below — it is stored locally in SQLite and ignored by Git.
              </p>

              <div className="flex flex-col gap-3 sm:flex-row">
                <input
                  type="password"
                  value={tmdbKeyInput}
                  onChange={(e) => setTmdbKeyInput(e.target.value)}
                  placeholder={
                    settings?.tmdbConfigured
                      ? "Enter new TMDB key to replace (or leave blank & click Save to clear)"
                      : "Paste your TMDB v3 API key..."
                  }
                  className="flex-1 rounded-full border border-white/10 bg-obsidian px-4 py-2 text-sm text-ice placeholder:text-mutedMeta focus:outline-none"
                />
                <button
                  onClick={() => void handleSaveTmdbKey()}
                  disabled={busy}
                  className="rounded-full bg-ice px-5 py-2 text-sm font-semibold text-obsidian hover:bg-white disabled:opacity-50"
                >
                  Save Key
                </button>
              </div>

              <div className="flex flex-wrap items-center justify-between gap-3 border-t border-white/10 pt-4">
                <div className="text-xs text-mutedMeta">
                  Local video thumbnails (<strong>ffmpeg</strong>):{" "}
                  <span className={settings?.ffmpegAvailable ? "text-online" : "text-amber-300"}>
                    {settings?.ffmpegAvailable ? "Detected" : "Not found in PATH"}
                  </span>
                </div>
                <div className="flex gap-2">
                  <button
                    onClick={() => void handleEnrichMetadata(false)}
                    disabled={enriching}
                    className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-obsidian/50 px-4 py-2 text-xs text-ice hover:bg-white/10 disabled:opacity-50"
                  >
                    <Sparkles className={`h-3.5 w-3.5 ${enriching ? "animate-pulse" : ""}`} />
                    {enriching ? "Enriching..." : "Enrich Missing"}
                  </button>
                  <button
                    onClick={() => void handleEnrichMetadata(true)}
                    disabled={enriching}
                    className="inline-flex items-center gap-2 rounded-full bg-ice px-4 py-2 text-xs font-semibold text-obsidian hover:bg-white disabled:opacity-50"
                  >
                    Refresh All Artwork
                  </button>
                </div>
              </div>

              {enrichReport && (
                <div className="rounded-2xl border border-white/10 bg-obsidian/50 px-4 py-3 text-xs text-mutedMeta">
                  Matched <strong className="text-ice">{enrichReport.enriched}</strong> · Thumbnails{" "}
                  <strong className="text-ice">{enrichReport.thumbnails}</strong> · Skipped{" "}
                  <strong className="text-ice">{enrichReport.skipped}</strong>
                  {enrichReport.tmdbKeyMissing && (
                    <span className="ml-2 text-amber-300">(TMDB key missing — skipped Movies/Series lookup)</span>
                  )}
                  {enrichReport.errors.length > 0 && (
                    <div className="mt-1 text-red-300">{enrichReport.errors.slice(0, 3).join(" · ")}</div>
                  )}
                </div>
              )}
            </section>
          </div>
        )}

        {/* FOLDERS TAB */}
        {activeTab === "folders" && (
          <div className="space-y-6">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h1 className="text-2xl font-bold">Shared Folders</h1>
                <p className="text-sm text-mutedMeta">
                  Add multiple folders tagged as Movies, Series, Anime, or Personal / Custom.
                </p>
              </div>
              <div className="flex gap-2">
                <button
                  onClick={() => void handleEnrichMetadata(false)}
                  disabled={enriching}
                  className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-slateSurface px-4 py-2 text-sm text-ice hover:bg-white/10 disabled:opacity-50"
                >
                  <Sparkles className={`h-4 w-4 ${enriching ? "animate-pulse" : ""}`} />
                  {enriching ? "Enriching..." : "Fetch Artwork"}
                </button>
                <button
                  onClick={handleScan}
                  disabled={busy}
                  className="inline-flex items-center gap-2 rounded-full bg-ice px-5 py-2 text-sm font-semibold text-obsidian hover:bg-white disabled:opacity-50"
                >
                  <RefreshCw className={`h-4 w-4 ${busy ? "animate-spin" : ""}`} />
                  Scan Now
                </button>
              </div>
            </div>

            {scanReport && (
              <div className="rounded-2xl border border-white/10 bg-slateSurface px-4 py-3 text-xs text-mutedMeta">
                Scanned {scanReport.foldersScanned} folder(s) in{" "}
                <span className="text-ice">{scanReport.durationMs} ms</span> ·{" "}
                {scanReport.addedOrUpdated} updated ·{" "}
                {scanReport.skippedUnchanged} unchanged · {scanReport.removed}{" "}
                removed
                {scanReport.errors.length > 0 && (
                  <span className="ml-2 text-red-300">
                    ({scanReport.errors.length} error(s))
                  </span>
                )}
              </div>
            )}

            {/* Add Folder */}
            <section className="space-y-3 rounded-3xl border border-white/10 bg-slateCard p-5">
              <div className="text-sm font-semibold">Add Folder</div>
              <div className="grid gap-3 md:grid-cols-[1fr_1.6fr_180px_auto]">
                <input
                  value={folderLabel}
                  onChange={(e) => setFolderLabel(e.target.value)}
                  placeholder="Label (e.g. Anime)"
                  className="rounded-full border border-white/10 bg-obsidian px-4 py-2 text-sm text-ice placeholder:text-mutedMeta focus:outline-none"
                />
                <div className="flex gap-2">
                  <input
                    value={folderPath}
                    onChange={(e) => setFolderPath(e.target.value)}
                    placeholder="D:\Media\Anime"
                    className="flex-1 rounded-full border border-white/10 bg-obsidian px-4 py-2 text-sm text-ice placeholder:text-mutedMeta focus:outline-none"
                  />
                  <button
                    onClick={handleBrowseFolder}
                    className="rounded-full border border-white/15 px-3.5 py-2 text-xs text-ice hover:bg-white/10"
                  >
                    Browse
                  </button>
                </div>
                <select
                  value={folderCategory}
                  onChange={(e) =>
                    setFolderCategory(e.target.value as FolderCategory)
                  }
                  className="rounded-full border border-white/10 bg-obsidian px-4 py-2 text-sm text-ice focus:outline-none"
                >
                  {CATEGORIES.map((c) => (
                    <option key={c.value} value={c.value}>
                      {c.label}
                    </option>
                  ))}
                </select>
                <button
                  onClick={handleAddFolder}
                  disabled={busy}
                  className="inline-flex items-center justify-center gap-2 rounded-full bg-ice px-5 py-2 text-sm font-semibold text-obsidian hover:bg-white disabled:opacity-50"
                >
                  <FolderPlus className="h-4 w-4" />
                  Add
                </button>
              </div>
            </section>

            {/* Folder list + tree preview */}
            <div className="space-y-4">
              {folders.length === 0 ? (
                <div className="rounded-3xl border border-dashed border-white/15 p-10 text-center text-sm text-mutedMeta">
                  No shared folders added yet. Click <strong>Browse</strong> above
                  to point Muxy at one or more folders.
                </div>
              ) : (
                folders.map((folder) => {
                  const files = catalog.filter(
                    (c) => c.isLocal && c.folderId === folder.id,
                  );
                  return (
                    <div
                      key={folder.id}
                      className="rounded-2xl border border-white/10 bg-slateSurface p-4"
                    >
                      <div className="flex flex-wrap items-center justify-between gap-3">
                        <div className="flex items-center gap-3">
                          <FolderOpen className="h-5 w-5 text-ice" />
                          <div>
                            <div className="flex items-center gap-2 text-sm font-semibold">
                              <span>{folder.label}</span>
                              <span className="rounded-full bg-white/10 px-2 py-0.5 text-[10px] uppercase tracking-wider text-mutedMeta">
                                {folder.category}
                              </span>
                            </div>
                            <div className="text-xs text-mutedMeta">
                              {folder.path} · {folder.itemCount} file(s)
                            </div>
                          </div>
                        </div>
                        <button
                          onClick={() => handleRemoveFolder(folder.id)}
                          className="inline-flex items-center gap-1 rounded-full border border-red-400/20 px-3 py-1 text-xs text-red-300 hover:bg-red-950/40"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                          Remove
                        </button>
                      </div>
                      {files.length > 0 && (
                        <div className="mt-3 max-h-56 space-y-1 overflow-y-auto border-t border-white/5 pt-3">
                          {files.map((f) => (
                            <div
                              key={f.id}
                              className="flex items-center justify-between rounded-lg px-2 py-1 text-xs hover:bg-white/5"
                            >
                              <span className="truncate font-mono text-ice/90">
                                {f.relativePath}
                              </span>
                              <span className="ml-4 shrink-0 text-mutedMeta">
                                {formatBytes(f.sizeBytes)}
                              </span>
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  );
                })
              )}
            </div>
          </div>
        )}

        {/* HOME / MOVIES / SERIES / ANIME TABS */}
        {(activeTab === "home" ||
          activeTab === "movies" ||
          activeTab === "series" ||
          activeTab === "anime") && (
          <div className="space-y-8">
            {/* Hero / Detail Spotlight (Ref #2 + #3) */}
            <section className="relative overflow-hidden rounded-3xl border border-white/10 bg-slateSurface">
              {selected && (selected.backdropUrl || selected.posterUrl || selected.thumbnailUrl) && (
                <img
                  src={selected.backdropUrl || selected.posterUrl || selected.thumbnailUrl}
                  alt={selected.title}
                  className={`pointer-events-none absolute inset-0 h-full w-full object-cover opacity-40 transition duration-500 ${
                    selected.online ? "" : "grayscale blur-sm"
                  }`}
                />
              )}
              <div className="muxy-hero-fade relative px-8 py-10 md:px-12 md:py-14">
                <div className="mb-4 flex flex-wrap items-center gap-2">
                  <span className="rounded-full bg-white/10 px-3 py-1 text-xs font-medium uppercase tracking-wider text-ice">
                    {selected ? selected.category : "Muxy Library"}
                  </span>
                  {selected?.year && (
                    <span className="rounded-full bg-white/10 px-2.5 py-1 text-xs text-ice">
                      {selected.year}
                    </span>
                  )}
                  {selected?.rating && (
                    <span className="inline-flex items-center gap-1 rounded-full bg-amber-500/20 px-2.5 py-1 text-xs font-medium text-amber-300">
                      <Star className="h-3 w-3 fill-current" />
                      {selected.rating.toFixed(1)}
                    </span>
                  )}
                  {selected?.season != null && selected?.episode != null && (
                    <span className="rounded-full bg-white/10 px-2.5 py-1 text-xs text-ice">
                      S{String(selected.season).padStart(2, "0")}E{String(selected.episode).padStart(2, "0")}
                    </span>
                  )}
                  {selected?.season == null && selected?.episode != null && (
                    <span className="rounded-full bg-white/10 px-2.5 py-1 text-xs text-ice">
                      Ep {selected.episode}
                    </span>
                  )}
                  {selected && (
                    <span
                      className={`inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-xs font-medium ${
                        selected.online
                          ? "bg-online/15 text-online"
                          : "bg-offline/25 text-mutedMeta"
                      }`}
                    >
                      {selected.online ? (
                        <span className="h-1.5 w-1.5 rounded-full bg-online" />
                      ) : (
                        <WifiOff className="h-3.5 w-3.5" />
                      )}
                      {selected.online
                        ? `Online · ${selected.deviceName}`
                        : `Offline · ${selected.deviceName} · ${formatRelativeTime(selected.lastSeenMs)}`}
                    </span>
                  )}
                </div>

                <h1 className="max-w-2xl text-3xl font-bold tracking-tight md:text-5xl">
                  {selected ? selected.title : "Ready to Index Your Media"}
                </h1>
                {selected?.genres && selected.genres.length > 0 && (
                  <div className="mt-2 flex flex-wrap gap-1.5">
                    {selected.genres.slice(0, 4).map((g) => (
                      <span
                        key={g}
                        className="rounded-full border border-white/15 bg-obsidian/40 px-2.5 py-0.5 text-[11px] text-ice/90"
                      >
                        {g}
                      </span>
                    ))}
                  </div>
                )}
                <p className="mt-3 max-w-2xl line-clamp-3 text-sm leading-relaxed text-mutedMeta">
                  {selected
                    ? selected.overview ||
                      `${selected.relativePath} · ${formatBytes(selected.sizeBytes)} · ${selected.container?.toUpperCase() ?? "VIDEO"}`
                    : "Add one or more folders in the Folders tab, or pair another Windows, Linux, or Android device in the Devices tab."}
                </p>

                <div className="mt-7 flex flex-wrap items-center gap-3">
                  <button
                    disabled={!selected || !selected.online}
                    onClick={() => selected && void handleWatch(selected)}
                    className={`inline-flex items-center gap-2 rounded-full px-6 py-2.5 text-sm font-semibold transition ${
                      selected && selected.online
                        ? "bg-ice text-obsidian hover:bg-white"
                        : "cursor-not-allowed bg-white/10 text-mutedMeta"
                    }`}
                  >
                    <Play className="h-4 w-4 fill-current" />
                    {!selected
                      ? "Watch"
                      : !selected.online
                        ? "Device Offline"
                        : selected.progress &&
                            !selected.progress.watched &&
                            selected.progress.positionMs > 5000
                          ? `Resume · ${formatDuration(selected.progress.positionMs)}`
                          : "Watch"}
                  </button>
                  <button
                    disabled={!selected || selected.isLocal || !selected.online}
                    onClick={() => selected && void handleDownload(selected)}
                    className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-obsidian/40 px-5 py-2.5 text-sm text-ice hover:bg-white/10 disabled:cursor-not-allowed disabled:opacity-45"
                  >
                    <ArrowDownToLine className="h-4 w-4" />
                    {selected?.isLocal ? "Already Local" : "Download"}
                  </button>
                  <button
                    disabled={!selected}
                    title="Temporary share link arrives in Phase 5"
                    className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-obsidian/40 px-5 py-2.5 text-sm text-ice hover:bg-white/10 disabled:cursor-not-allowed disabled:opacity-45"
                  >
                    <Share2 className="h-4 w-4" />
                    Share Link
                  </button>
                  {selected && (
                    <button
                      onClick={() => setFixMatchEntry(selected)}
                      className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-obsidian/40 px-5 py-2.5 text-sm text-ice hover:bg-white/10"
                    >
                      <Sparkles className="h-4 w-4" />
                      Fix Match
                    </button>
                  )}
                  <button
                    onClick={() => setActiveTab("folders")}
                    className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-obsidian/40 px-5 py-2.5 text-sm text-ice hover:bg-white/10"
                  >
                    <FolderOpen className="h-4 w-4" />
                    Folders
                  </button>
                </div>
              </div>
            </section>

            {/* Common Library Grid */}
            <section className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h2 className="text-lg font-semibold">
                  {activeTab === "home"
                    ? "All Devices Library"
                    : `${activeTab[0].toUpperCase()}${activeTab.slice(1)}`}
                </h2>
                <div className="flex items-center gap-3">
                  {selectedBatch.size > 0 && (
                    <button
                      onClick={() => void handleDownloadBatch()}
                      disabled={busy}
                      className="inline-flex items-center gap-1.5 rounded-full bg-ice px-4 py-1.5 text-xs font-semibold text-obsidian hover:bg-white disabled:opacity-50"
                    >
                      <ArrowDownToLine className="h-3.5 w-3.5" />
                      Download Selected ({selectedBatch.size})
                    </button>
                  )}
                  <span className="text-xs text-mutedMeta">
                    {filteredCatalog.length} item(s)
                  </span>
                </div>
              </div>

              {filteredCatalog.length === 0 ? (
                <div className="rounded-3xl border border-dashed border-white/15 p-12 text-center">
                  <Film className="mx-auto mb-3 h-8 w-8 text-mutedMeta" />
                  <p className="text-sm text-mutedMeta">
                    No media indexed yet. Open <strong>Folders</strong> to add a
                    directory or <strong>Devices</strong> to pair another machine.
                  </p>
                </div>
              ) : (
                <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                  {filteredCatalog.map((item) => (
                    <div
                      key={item.id}
                      role="button"
                      tabIndex={0}
                      onClick={() => setSelected(item)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          setSelected(item);
                        }
                      }}
                      className={`group relative cursor-pointer overflow-hidden rounded-2xl border bg-slateCard text-left transition ${
                        selected?.id === item.id
                          ? "border-ice/50"
                          : "border-white/10 hover:border-white/25"
                      }`}
                    >
                      <div className="relative flex h-56 w-full items-center justify-center overflow-hidden bg-slateSurface">
                        {item.posterUrl || item.thumbnailUrl ? (
                          <img
                            src={item.posterUrl || item.thumbnailUrl}
                            alt={item.title}
                            loading="lazy"
                            className={`h-full w-full object-cover transition duration-300 group-hover:scale-105 ${
                              item.online ? "" : "muxy-offline-poster"
                            }`}
                          />
                        ) : (
                          <div
                            className={`flex h-full w-full items-center justify-center bg-gradient-to-br from-slateSurface via-[#2b3945] to-[#11171d] ${
                              item.online ? "" : "muxy-offline-poster"
                            }`}
                          >
                            <Film className="h-10 w-10 text-white/20" />
                          </div>
                        )}
                        {!item.isLocal && item.online && (
                          <button
                            type="button"
                            onClick={(e) => {
                              e.stopPropagation();
                              toggleBatchItem(item.id);
                            }}
                            title="Select for batch download"
                            className="absolute left-2 top-2 rounded-lg bg-obsidian/75 p-1 text-ice backdrop-blur-sm hover:bg-obsidian"
                          >
                            {selectedBatch.has(item.id) ? (
                              <CheckSquare className="h-4 w-4 text-online" />
                            ) : (
                              <Square className="h-4 w-4 text-white/60" />
                            )}
                          </button>
                        )}
                        {!item.online && (
                          <div className="absolute inset-0 flex items-center justify-center p-3">
                            <span className="inline-flex items-center gap-1.5 rounded-full bg-obsidian/85 px-3 py-1 text-xs font-medium text-ice backdrop-blur-sm">
                              <WifiOff className="h-3.5 w-3.5" />
                              Offline · {item.deviceName}
                            </span>
                          </div>
                        )}
                        {item.progress && item.progress.watched && (
                          <span className="absolute right-2 top-2 rounded-full bg-online/90 px-2 py-0.5 text-[10px] font-semibold text-obsidian">
                            Watched
                          </span>
                        )}
                        {item.progress &&
                          !item.progress.watched &&
                          item.progress.durationMs > 0 &&
                          item.progress.positionMs > 5000 && (
                            <div className="absolute bottom-0 left-0 right-0 h-1 bg-black/60">
                              <div
                                className="h-full bg-ice"
                                style={{
                                  width: `${Math.min(
                                    100,
                                    (item.progress.positionMs /
                                      item.progress.durationMs) *
                                      100,
                                  )}%`,
                                }}
                              />
                            </div>
                          )}
                      </div>
                      <div className="p-3.5">
                        <div className="truncate text-sm font-medium text-ice">
                          {item.title}
                        </div>
                        <div className="mt-1 flex items-center justify-between text-xs text-mutedMeta">
                          <span className="truncate">{item.deviceName}</span>
                          <span className="ml-2 shrink-0">
                            {formatBytes(item.sizeBytes)}
                          </span>
                        </div>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </section>
          </div>
        )}
      </main>

      {activePlayback && (
        <VideoPlayerModal
          source={activePlayback}
          onClose={() => setActivePlayback(null)}
          onProgressSaved={() => void refreshAll()}
        />
      )}

      {mpvState?.running && (
        <MpvControllerBar
          initialState={mpvState}
          onStopped={() => {
            setMpvState(null);
            void refreshAll();
          }}
        />
      )}

      {fixMatchEntry && (
        <FixMatchModal
          entry={fixMatchEntry}
          onClose={() => setFixMatchEntry(null)}
          onApplied={() => {
            setNotice(`Updated metadata match for "${fixMatchEntry.title}".`);
            void refreshAll();
          }}
        />
      )}
    </div>
  );
}
