import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { QRCodeSVG } from "qrcode.react";
import {
  ArrowDownToLine,
  ArrowLeftRight,
  Bell,
  CheckSquare,
  ChevronLeft,
  ChevronRight,
  Clapperboard,
  Film,
  FolderOpen,
  FolderPlus,
  HardDrive,
  Home,
  Laptop,
  MonitorSmartphone,
  Palette,
  Pause,
  Play,
  QrCode,
  RefreshCw,
  Search,
  Settings,
  SlidersHorizontal,
  Smartphone,
  Sparkles,
  Square,
  Star,
  Trash2,
  Tv,
  UserRound,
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
import { HeroCarousel } from "./components/HeroCarousel";
import { TheaterPlayerView } from "./components/TheaterPlayerView";
import { ThemeLabDrawer } from "./components/ThemeLabDrawer";
import {
  applyUiPrefsToDom,
  loadUiPrefs,
  saveUiPrefs,
  type UiPreferences,
} from "./styles/themes";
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
  | "personal"
  | "transfers"
  | "folders"
  | "devices"
  | "settings";

type QuickScope = "all" | "online" | "local";

interface TheaterSession {
  entry: CatalogEntry;
  mode: "html5" | "mpv";
  source: PlaybackSource | null;
  mpvInitial: MpvState | null;
}

const PRIMARY_NAV: { id: NavTab; label: string; icon: typeof Home }[] = [
  { id: "home", label: "Home", icon: Home },
  { id: "movies", label: "Movies", icon: Film },
  { id: "series", label: "Series", icon: Tv },
  { id: "anime", label: "Anime", icon: Clapperboard },
  { id: "personal", label: "Personal", icon: UserRound },
  { id: "transfers", label: "Transfers", icon: ArrowLeftRight },
  { id: "folders", label: "Folders", icon: FolderOpen },
  { id: "devices", label: "Devices", icon: MonitorSmartphone },
];

const CATEGORIES: { value: FolderCategory; label: string }[] = [
  { value: "movies", label: "Movies" },
  { value: "series", label: "Series" },
  { value: "anime", label: "Anime" },
  { value: "personal", label: "Personal / Custom" },
];

const HTML5_FRIENDLY_EXTS = new Set(["mp4", "m4v", "webm", "mov"]);

function PlatformIcon({ platform }: { platform: DeviceInfo["platform"] }) {
  if (platform === "android") return <Smartphone className="h-5 w-5" />;
  if (platform === "linux") return <HardDrive className="h-5 w-5" />;
  return <Laptop className="h-5 w-5" />;
}

export default function App() {
  // Live UI Theme & Layout Lab state
  const [uiPrefs, setUiPrefs] = useState<UiPreferences>(() => loadUiPrefs());
  const [showThemeLab, setShowThemeLab] = useState(false);

  const [activeTab, setActiveTab] = useState<NavTab>("home");
  const [search, setSearch] = useState("");
  const [quickScope, setQuickScope] = useState<QuickScope>("all");
  const [showFilters, setShowFilters] = useState(false);
  const [selectedGenre, setSelectedGenre] = useState<string>("All");
  const [heroIdx, setHeroIdx] = useState(0);
  const genreStripRef = useRef<HTMLDivElement | null>(null);

  const [status, setStatus] = useState<NodeStatus | null>(null);
  const [folders, setFolders] = useState<SharedFolder[]>([]);
  const [catalog, setCatalog] = useState<CatalogEntry[]>([]);
  const [peers, setPeers] = useState<DeviceInfo[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [scanReport, setScanReport] = useState<ScanReport | null>(null);
  const [theater, setTheater] = useState<TheaterSession | null>(null);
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

  // Apply live CSS tokens whenever user tweaks UI Lab
  useEffect(() => {
    applyUiPrefsToDom(uiPrefs);
    saveUiPrefs(uiPrefs);
  }, [uiPrefs]);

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
    void refreshAll();
    const timer = window.setInterval(() => void refreshAll(), 3_000);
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

  // Derived Continue Watching rail (Ref #1 sidebar bottom!)
  const continueWatching = useMemo(() => {
    return catalog
      .filter(
        (e) =>
          e.progress &&
          !e.progress.watched &&
          e.progress.positionMs > 5000 &&
          e.progress.durationMs > 0,
      )
      .sort((a, b) => (b.progress?.updatedAtMs ?? 0) - (a.progress?.updatedAtMs ?? 0))
      .slice(0, 4);
  }, [catalog]);

  // Derived genre pills from catalog metadata
  const availableGenres = useMemo(() => {
    const counts = new Map<string, number>();
    catalog.forEach((item) => {
      item.genres?.forEach((g) => {
        counts.set(g, (counts.get(g) ?? 0) + 1);
      });
    });
    const sorted = [...counts.entries()]
      .sort((a, b) => b[1] - a[1])
      .map(([g]) => g);
    return ["All", ...sorted.slice(0, 12)];
  }, [catalog]);

  const isBrowseTab =
    activeTab === "home" ||
    activeTab === "movies" ||
    activeTab === "series" ||
    activeTab === "anime" ||
    activeTab === "personal";

  const filteredCatalog = useMemo(() => {
    const q = search.trim().toLowerCase();
    return catalog.filter((entry) => {
      if (
        (activeTab === "movies" ||
          activeTab === "series" ||
          activeTab === "anime" ||
          activeTab === "personal") &&
        entry.category !== activeTab
      ) {
        return false;
      }
      if (quickScope === "online" && !entry.online) return false;
      if (quickScope === "local" && !entry.isLocal) return false;
      if (
        selectedGenre !== "All" &&
        !(entry.genres ?? []).some(
          (g) => g.toLowerCase() === selectedGenre.toLowerCase(),
        )
      ) {
        return false;
      }
      if (!q) return true;
      return (
        entry.title.toLowerCase().includes(q) ||
        entry.relativePath.toLowerCase().includes(q) ||
        entry.deviceName.toLowerCase().includes(q) ||
        (entry.genres ?? []).some((g) => g.toLowerCase().includes(q))
      );
    });
  }, [activeTab, catalog, search, quickScope, selectedGenre]);

  const gridColsClass = useMemo(() => {
    if (uiPrefs.density === "cozy") {
      return "grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 2xl:grid-cols-5 gap-5";
    }
    if (uiPrefs.density === "dense") {
      return "grid-cols-2 sm:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 2xl:grid-cols-7 gap-3";
    }
    return "grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 gap-4";
  }, [uiPrefs.density]);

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

  // Hybrid inline theater launcher:
  // - HTML5-friendly formats (MP4/WebM) open inline with real-time 15fps Ambilight halo
  // - MKV/AVI/etc. (or forced mpv) open mpv GPU Direct Play + inline Ambient Theater controls
  const launchMpvTheater = async (entry: CatalogEntry) => {
    const mpv = await muxyApi.mpvPlay(entry.id, entry.deviceId);
    setTheater({ entry, mode: "mpv", source: null, mpvInitial: mpv });
  };

  const handleWatch = async (entry: CatalogEntry, forceMpv = false) => {
    if (!entry.online) return;
    setError(null);
    const ext = (entry.container ?? "").toLowerCase();
    const tryInlineHtml5 = !forceMpv && HTML5_FRIENDLY_EXTS.has(ext);
    try {
      if (tryInlineHtml5) {
        const source = await muxyApi.getPlaybackSource(entry.id, entry.deviceId);
        setTheater({ entry, mode: "html5", source, mpvInitial: null });
      } else {
        await launchMpvTheater(entry);
      }
    } catch {
      try {
        const source = await muxyApi.getPlaybackSource(entry.id, entry.deviceId);
        setTheater({ entry, mode: "html5", source, mpvInitial: null });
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
      setTheater(null);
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

  const navigate = (tab: NavTab) => {
    setTheater(null);
    setActiveTab(tab);
    setSelectedGenre("All");
    setHeroIdx(0);
  };

  return (
    <div className="flex h-screen overflow-hidden bg-obsidian text-ice">
      {/* LEFT SIDEBAR (Reference Image 1) */}
      <aside className="muxy-sidebar-bg hidden w-60 shrink-0 flex-col justify-between md:flex">
        <div className="flex min-h-0 flex-1 flex-col overflow-y-auto px-4 py-5 muxy-no-scrollbar">
          {/* Brand Logo */}
          <button
            onClick={() => navigate("home")}
            className="mb-7 flex items-center gap-2.5 px-2 text-left"
          >
            <span className="flex h-8 w-8 items-center justify-center rounded-xl bg-accent text-accentInk shadow-lg">
              <Play className="ml-0.5 h-4 w-4 fill-current" />
            </span>
            <span className="text-xl font-bold tracking-tight text-ice">
              muxy
            </span>
          </button>

          {/* Primary Nav */}
          <nav className="space-y-1">
            {PRIMARY_NAV.map((item) => {
              const Icon = item.icon;
              const active = !theater && activeTab === item.id;
              return (
                <button
                  key={item.id}
                  onClick={() => navigate(item.id)}
                  className={`flex w-full items-center justify-between rounded-mxSm px-3 py-2.5 text-sm font-medium transition ${
                    active
                      ? "bg-white/10 text-ice shadow-sm"
                      : "text-mutedMeta hover:bg-white/5 hover:text-ice"
                  }`}
                >
                  <span className="flex items-center gap-3">
                    <Icon
                      className={`h-4 w-4 ${active ? "text-accent" : "opacity-80"}`}
                    />
                    {item.label}
                  </span>
                  {item.id === "transfers" && activeTransferCount > 0 && (
                    <span className="inline-flex h-5 min-w-[20px] items-center justify-center rounded-full bg-accent px-1.5 text-[10px] font-bold text-accentInk">
                      {activeTransferCount}
                    </span>
                  )}
                </button>
              );
            })}
          </nav>

          <div className="my-5 border-t border-white/5" />

          {/* Utility Nav */}
          <nav className="space-y-1">
            <button
              onClick={() => navigate("settings")}
              className={`flex w-full items-center gap-3 rounded-mxSm px-3 py-2.5 text-sm font-medium transition ${
                !theater && activeTab === "settings"
                  ? "bg-white/10 text-ice"
                  : "text-mutedMeta hover:bg-white/5 hover:text-ice"
              }`}
            >
              <Settings
                className={`h-4 w-4 ${
                  !theater && activeTab === "settings" ? "text-accent" : "opacity-80"
                }`}
              />
              Settings
            </button>
          </nav>

          {/* Continue Watching Rail (Ref #1 bottom sidebar!) */}
          {continueWatching.length > 0 && (
            <div className="mt-7 space-y-2.5">
              <div className="flex items-center gap-2 px-2 text-xs font-semibold text-ice/90">
                <Clapperboard className="h-3.5 w-3.5 text-accent" />
                Continue Watching
              </div>
              <div className="space-y-2.5">
                {continueWatching.map((entry) => {
                  const art =
                    entry.backdropUrl || entry.thumbnailUrl || entry.posterUrl;
                  const pct =
                    entry.progress && entry.progress.durationMs > 0
                      ? Math.min(
                          100,
                          Math.round(
                            (entry.progress.positionMs /
                              entry.progress.durationMs) *
                              100,
                          ),
                        )
                      : 0;
                  return (
                    <button
                      key={entry.id}
                      disabled={!entry.online}
                      onClick={() => void handleWatch(entry)}
                      className="group relative block h-24 w-full overflow-hidden rounded-mxSm border border-white/10 bg-slateCard text-left transition hover:border-accent/50 disabled:opacity-50"
                    >
                      {art ? (
                        <img
                          src={art}
                          alt={entry.title}
                          className={`h-full w-full object-cover transition duration-300 group-hover:scale-105 ${
                            entry.online ? "" : "muxy-offline-poster"
                          }`}
                        />
                      ) : (
                        <div className="h-full w-full bg-gradient-to-br from-slateSurface to-obsidian" />
                      )}
                      <div className="absolute inset-0 bg-gradient-to-t from-black/85 via-black/25 to-black/40" />
                      <div className="absolute left-2.5 right-2.5 top-2 truncate text-[11px] font-semibold text-white drop-shadow">
                        {entry.title}
                      </div>
                      <div className="absolute bottom-2 left-2.5 right-2.5 flex items-center justify-between gap-2">
                        <span className="flex h-6 w-6 items-center justify-center rounded-full bg-white/85 text-obsidian transition group-hover:scale-110 group-hover:bg-accent group-hover:text-accentInk">
                          <Play className="ml-0.5 h-3 w-3 fill-current" />
                        </span>
                        <div className="flex items-center gap-1 text-[10px] font-medium">
                          {entry.season != null && entry.episode != null ? (
                            <span className="rounded bg-black/55 px-1.5 py-0.5 text-white/90 backdrop-blur-sm">
                              S{entry.season} E{entry.episode}
                            </span>
                          ) : (
                            <span className="rounded bg-black/55 px-1.5 py-0.5 text-white/90 backdrop-blur-sm">
                              {formatDuration(entry.progress?.positionMs ?? 0)}
                            </span>
                          )}
                          <span className="rounded bg-accent/90 px-1.5 py-0.5 font-bold text-accentInk">
                            {pct}%
                          </span>
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>
          )}
        </div>
      </aside>

      {/* RIGHT CONTENT COLUMN */}
      <div className="flex min-w-0 flex-1 flex-col">
        {/* TOP BAR (Ref #1) */}
        <header className="z-20 flex shrink-0 flex-wrap items-center justify-between gap-3 border-b border-white/5 bg-obsidian/80 px-5 py-3.5 backdrop-blur-md">
          <div className="flex items-center gap-2.5">
            {/* Compact mobile logo fallback */}
            <button
              onClick={() => navigate("home")}
              className="flex h-8 w-8 items-center justify-center rounded-xl bg-accent text-accentInk md:hidden"
            >
              <Play className="ml-0.5 h-4 w-4 fill-current" />
            </button>

            <select
              value={isBrowseTab ? activeTab : "home"}
              onChange={(e) => navigate(e.target.value as NavTab)}
              className="rounded-full border border-white/10 bg-slateSurface px-3.5 py-2 text-xs font-medium text-ice focus:border-accent/50 focus:outline-none"
            >
              <option value="home">All Media</option>
              <option value="movies">Movies</option>
              <option value="series">Series</option>
              <option value="anime">Anime</option>
              <option value="personal">Personal</option>
            </select>
          </div>

          {/* Search Pill */}
          <div className="relative flex min-w-[200px] max-w-md flex-1 items-center gap-2 rounded-full border border-white/10 bg-slateSurface px-4 py-2 transition focus-within:border-accent/50">
            <Search className="h-4 w-4 shrink-0 text-mutedMeta" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Movies, series, anime, devices..."
              className="w-full bg-transparent text-xs text-ice placeholder:text-mutedMeta focus:outline-none"
            />
            {search && (
              <button
                onClick={() => setSearch("")}
                className="text-mutedMeta hover:text-ice"
                aria-label="Clear search"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            )}
            <button
              onClick={() => setShowFilters((v) => !v)}
              className={`rounded-full p-1 transition ${
                quickScope !== "all" || showFilters
                  ? "bg-accent text-accentInk"
                  : "text-mutedMeta hover:text-ice"
              }`}
              title="Filter Online / Local"
            >
              <SlidersHorizontal className="h-3.5 w-3.5" />
            </button>

            {showFilters && (
              <div className="absolute right-0 top-12 z-30 flex items-center gap-1.5 rounded-full border border-white/15 bg-slateCard p-1.5 shadow-xl muxy-enter">
                {(
                  [
                    ["all", "All"],
                    ["online", "Online Only"],
                    ["local", "Local Only"],
                  ] as [QuickScope, string][]
                ).map(([val, label]) => (
                  <button
                    key={val}
                    onClick={() => setQuickScope(val)}
                    className={`rounded-full px-3 py-1 text-[11px] font-medium transition ${
                      quickScope === val
                        ? "bg-ice text-obsidian"
                        : "text-mutedMeta hover:text-ice"
                    }`}
                  >
                    {label}
                  </button>
                ))}
              </div>
            )}
          </div>

          {/* Right Action Pills */}
          <div className="flex items-center gap-2">
            {/* Live UI Lab Switcher Button */}
            <button
              onClick={() => setShowThemeLab((v) => !v)}
              className={`inline-flex items-center gap-1.5 rounded-full border px-3.5 py-2 text-xs font-medium transition ${
                showThemeLab
                  ? "border-accent/60 bg-accent text-accentInk"
                  : "border-white/10 bg-slateSurface text-ice hover:border-accent/50"
              }`}
              title="Open live Theme & Animation Lab"
            >
              <Palette className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">UI Lab</span>
            </button>

            <button
              onClick={() => navigate("transfers")}
              className="relative flex h-9 w-9 items-center justify-center rounded-full border border-white/10 bg-slateSurface text-mutedMeta transition hover:text-ice"
              title="Transfers"
            >
              <Bell className="h-4 w-4" />
              {activeTransferCount > 0 && (
                <span className="absolute right-1.5 top-1.5 h-2 w-2 rounded-full bg-accent" />
              )}
            </button>

            <button
              onClick={() => navigate("devices")}
              className="flex items-center gap-2.5 rounded-full border border-white/10 bg-slateSurface py-1.5 pl-2 pr-3.5 text-xs transition hover:border-white/25"
            >
              <span className="flex h-6 w-6 items-center justify-center rounded-full bg-obsidian text-ice">
                <PlatformIcon platform={status?.platform ?? "windows"} />
              </span>
              <span className="hidden flex-col text-left leading-tight sm:flex">
                <span className="max-w-[100px] truncate font-semibold text-ice">
                  {status?.deviceName ?? "Muxy"}
                </span>
                <span className="flex items-center gap-1 text-[10px] text-mutedMeta">
                  <span
                    className={`h-1.5 w-1.5 rounded-full ${
                      status?.tailscaleIp ? "bg-online" : "bg-offline"
                    }`}
                  />
                  {status?.tailscaleIp
                    ? status.tailscaleIp
                    : status
                      ? `LAN :${status.listenPort}`
                      : "Preview"}
                </span>
              </span>
            </button>
          </div>
        </header>

        {/* SCROLLABLE MAIN STAGE */}
        <main className="min-h-0 flex-1 overflow-y-auto px-5 py-6 md:px-7">
          <div className="mx-auto max-w-[1440px] space-y-7">
            {error && (
              <div className="flex items-center justify-between rounded-mx border border-red-400/30 bg-red-950/40 px-4 py-3 text-sm text-red-200 muxy-enter">
                <span>{error}</span>
                <button
                  onClick={() => setError(null)}
                  className="text-xs text-red-300 underline"
                >
                  Dismiss
                </button>
              </div>
            )}

            {notice && !theater && (
              <div className="flex items-center justify-between rounded-mx border border-online/30 bg-online/10 px-4 py-3 text-sm text-online muxy-enter">
                <span>{notice}</span>
                <button
                  onClick={() => setNotice(null)}
                  className="text-xs underline"
                >
                  Dismiss
                </button>
              </div>
            )}

            {/* INLINE AMBIENT THEATER PLAYER (No popup! Ref #2) */}
            {theater ? (
              <TheaterPlayerView
                entry={theater.entry}
                mode={theater.mode}
                source={theater.source}
                mpvInitial={theater.mpvInitial}
                onBack={() => {
                  setTheater(null);
                  void refreshAll();
                }}
                onSwitchToMpv={(entry) => void launchMpvTheater(entry)}
                onProgressSaved={() => void refreshAll()}
              />
            ) : (
              <>
                {/* BROWSE VIEWS: Home / Movies / Series / Anime / Personal */}
                {isBrowseTab && (
                  <div className="space-y-7 muxy-enter">
                    <HeroCarousel
                      items={filteredCatalog}
                      activeIndex={heroIdx}
                      layout={uiPrefs.heroLayout}
                      onIndexChange={setHeroIdx}
                      onWatch={(entry) => void handleWatch(entry)}
                      onDownload={(entry) => void handleDownload(entry)}
                      onFixMatch={(entry) => setFixMatchEntry(entry)}
                      onOpenFolders={() => navigate("folders")}
                    />

                    {/* Genre Pill Strip with scroll arrows (Ref #1) */}
                    {availableGenres.length > 1 && (
                      <div className="flex items-center gap-2">
                        <div
                          ref={genreStripRef}
                          className="muxy-no-scrollbar flex flex-1 items-center gap-2 overflow-x-auto py-1"
                        >
                          {availableGenres.map((genre) => {
                            const active = selectedGenre === genre;
                            return (
                              <button
                                key={genre}
                                onClick={() => setSelectedGenre(genre)}
                                className={`shrink-0 rounded-full px-4 py-1.5 text-xs font-medium transition ${
                                  active
                                    ? "bg-ice text-obsidian shadow"
                                    : "border border-white/10 bg-slateSurface text-ice/80 hover:border-white/25 hover:text-ice"
                                }`}
                              >
                                {genre}
                              </button>
                            );
                          })}
                        </div>
                        <div className="hidden shrink-0 items-center gap-1 sm:flex">
                          <button
                            onClick={() =>
                              genreStripRef.current?.scrollBy({
                                left: -240,
                                behavior: "smooth",
                              })
                            }
                            className="flex h-8 w-8 items-center justify-center rounded-full border border-white/10 bg-slateSurface text-mutedMeta hover:text-ice"
                            aria-label="Scroll genres left"
                          >
                            <ChevronLeft className="h-4 w-4" />
                          </button>
                          <button
                            onClick={() =>
                              genreStripRef.current?.scrollBy({
                                left: 240,
                                behavior: "smooth",
                              })
                            }
                            className="flex h-8 w-8 items-center justify-center rounded-full border border-white/10 bg-slateSurface text-mutedMeta hover:text-ice"
                            aria-label="Scroll genres right"
                          >
                            <ChevronRight className="h-4 w-4" />
                          </button>
                        </div>
                      </div>
                    )}

                    {/* Library Shelf / Grid */}
                    <section className="space-y-4">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex items-center gap-3">
                          <h2 className="text-lg font-bold tracking-tight text-ice">
                            {activeTab === "home"
                              ? "Library"
                              : `${activeTab[0].toUpperCase()}${activeTab.slice(1)}`}
                          </h2>
                          <span className="rounded-full bg-slateSurface px-2.5 py-0.5 text-[11px] text-mutedMeta">
                            {filteredCatalog.length}
                          </span>
                        </div>
                        <div className="flex items-center gap-2">
                          {selectedBatch.size > 0 && (
                            <button
                              onClick={() => void handleDownloadBatch()}
                              disabled={busy}
                              className="inline-flex items-center gap-1.5 rounded-full bg-accent px-4 py-1.5 text-xs font-semibold text-accentInk shadow hover:opacity-90 disabled:opacity-50"
                            >
                              <ArrowDownToLine className="h-3.5 w-3.5" />
                              Download Selected ({selectedBatch.size})
                            </button>
                          )}
                        </div>
                      </div>

                      {filteredCatalog.length === 0 ? (
                        <div className="rounded-mxLg border border-dashed border-white/15 bg-slateSurface/40 p-12 text-center">
                          <Film className="mx-auto mb-3 h-8 w-8 text-mutedMeta" />
                          <p className="text-sm text-mutedMeta">
                            No media matches here yet. Open{" "}
                            <button
                              onClick={() => navigate("folders")}
                              className="font-semibold text-accent hover:underline"
                            >
                              Folders
                            </button>{" "}
                            to add directories or{" "}
                            <button
                              onClick={() => navigate("devices")}
                              className="font-semibold text-accent hover:underline"
                            >
                              Devices
                            </button>{" "}
                            to pair another machine.
                          </p>
                        </div>
                      ) : (
                        <div className={`grid ${gridColsClass}`}>
                          {filteredCatalog.map((item) => {
                            const art = item.posterUrl || item.thumbnailUrl;
                            const pct =
                              item.progress &&
                              !item.progress.watched &&
                              item.progress.durationMs > 0 &&
                              item.progress.positionMs > 5000
                                ? Math.min(
                                    100,
                                    (item.progress.positionMs /
                                      item.progress.durationMs) *
                                      100,
                                  )
                                : 0;
                            return (
                              <article
                                key={item.id}
                                className="group flex flex-col gap-2"
                              >
                                <div
                                  role="button"
                                  tabIndex={0}
                                  onClick={() => {
                                    if (item.online) void handleWatch(item);
                                  }}
                                  onKeyDown={(e) => {
                                    if (
                                      (e.key === "Enter" || e.key === " ") &&
                                      item.online
                                    ) {
                                      e.preventDefault();
                                      void handleWatch(item);
                                    }
                                  }}
                                  className="muxy-card-surface muxy-poster-hover relative aspect-[2/3] w-full cursor-pointer overflow-hidden border border-white/10"
                                >
                                  {art ? (
                                    <img
                                      src={art}
                                      alt={item.title}
                                      loading="lazy"
                                      className={`h-full w-full object-cover ${
                                        item.online ? "" : "muxy-offline-poster"
                                      }`}
                                    />
                                  ) : (
                                    <div
                                      className={`flex h-full w-full items-center justify-center bg-gradient-to-br from-slateSurface via-slateCard to-obsidian ${
                                        item.online ? "" : "muxy-offline-poster"
                                      }`}
                                    >
                                      <Film className="h-10 w-10 text-white/20" />
                                    </div>
                                  )}

                                  {/* Subtle bottom hover gradient & play button */}
                                  {item.online && (
                                    <div className="pointer-events-none absolute inset-0 flex items-center justify-center bg-black/0 opacity-0 transition duration-200 group-hover:bg-black/35 group-hover:opacity-100">
                                      <span className="flex h-12 w-12 items-center justify-center rounded-full bg-accent text-accentInk shadow-xl transition duration-200 group-hover:scale-100 scale-90">
                                        <Play className="ml-0.5 h-5 w-5 fill-current" />
                                      </span>
                                    </div>
                                  )}

                                  {/* Batch select checkbox */}
                                  {!item.isLocal && item.online && (
                                    <button
                                      type="button"
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        toggleBatchItem(item.id);
                                      }}
                                      title="Select for batch download"
                                      className="absolute left-2.5 top-2.5 rounded-lg bg-obsidian/70 p-1 text-ice backdrop-blur-md transition hover:bg-obsidian"
                                    >
                                      {selectedBatch.has(item.id) ? (
                                        <CheckSquare className="h-4 w-4 text-accent" />
                                      ) : (
                                        <Square className="h-4 w-4 text-white/70" />
                                      )}
                                    </button>
                                  )}

                                  {/* Hover Quick Actions (Fix Match / Download) */}
                                  <div className="absolute right-2.5 top-2.5 flex flex-col gap-1.5 opacity-0 transition duration-200 group-hover:opacity-100">
                                    <button
                                      type="button"
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        setFixMatchEntry(item);
                                      }}
                                      title="Fix Match"
                                      className="flex h-7 w-7 items-center justify-center rounded-full bg-obsidian/75 text-ice backdrop-blur-md hover:bg-accent hover:text-accentInk"
                                    >
                                      <Sparkles className="h-3.5 w-3.5" />
                                    </button>
                                    {!item.isLocal && item.online && (
                                      <button
                                        type="button"
                                        onClick={(e) => {
                                          e.stopPropagation();
                                          void handleDownload(item);
                                        }}
                                        title="Download"
                                        className="flex h-7 w-7 items-center justify-center rounded-full bg-obsidian/75 text-ice backdrop-blur-md hover:bg-accent hover:text-accentInk"
                                      >
                                        <ArrowDownToLine className="h-3.5 w-3.5" />
                                      </button>
                                    )}
                                  </div>

                                  {/* Watched badge */}
                                  {item.progress?.watched && (
                                    <span className="absolute bottom-2.5 right-2.5 rounded-full bg-online/90 px-2 py-0.5 text-[10px] font-bold text-obsidian">
                                      Watched
                                    </span>
                                  )}

                                  {/* Offline frosted pill */}
                                  {!item.online && (
                                    <div className="absolute inset-0 flex items-center justify-center p-3">
                                      <span className="inline-flex items-center gap-1.5 rounded-full bg-obsidian/85 px-3 py-1 text-[11px] font-medium text-ice backdrop-blur-md">
                                        <WifiOff className="h-3 w-3" />
                                        Offline · {item.deviceName}
                                      </span>
                                    </div>
                                  )}

                                  {/* Progress bar */}
                                  {pct > 0 && (
                                    <div className="absolute inset-x-0 bottom-0 h-1 bg-black/65">
                                      <div
                                        className="h-full bg-accent"
                                        style={{ width: `${pct}%` }}
                                      />
                                    </div>
                                  )}
                                </div>

                                {/* Poster Caption (Ref #1: Clean title + Year · ★ Rating) */}
                                <div className="px-0.5">
                                  <button
                                    onClick={() => {
                                      const i = filteredCatalog.findIndex(
                                        (x) => x.id === item.id,
                                      );
                                      if (i >= 0) setHeroIdx(i);
                                    }}
                                    className="block w-full truncate text-left text-[13px] font-semibold text-ice transition hover:text-accent"
                                  >
                                    {item.title}
                                  </button>
                                  <div className="mt-0.5 flex items-center justify-between gap-2 text-[11px] text-mutedMeta">
                                    <span className="flex items-center gap-1 truncate">
                                      {item.year && <span>{item.year}</span>}
                                      {item.year && item.rating && <span>·</span>}
                                      {item.rating && (
                                        <span className="inline-flex items-center gap-0.5 font-semibold text-accent">
                                          <Star className="h-2.5 w-2.5 fill-current" />
                                          {item.rating.toFixed(1)}
                                        </span>
                                      )}
                                      {!item.year && !item.rating && (
                                        <span className="truncate">{item.deviceName}</span>
                                      )}
                                    </span>
                                    <span className="shrink-0 opacity-75">
                                      {formatBytes(item.sizeBytes)}
                                    </span>
                                  </div>
                                </div>
                              </article>
                            );
                          })}
                        </div>
                      )}
                    </section>
                  </div>
                )}

                {/* TRANSFERS TAB */}
                {activeTab === "transfers" && (
                  <div className="space-y-6 muxy-enter">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                      <div>
                        <h1 className="text-2xl font-bold">Transfers</h1>
                        <p className="text-sm text-mutedMeta">
                          Built-in <strong>aria2c</strong> with session resume & live
                          sender/receiver status. Destination:{" "}
                          <span className="text-ice">
                            {status?.downloadDir ?? "Downloads/muxy"}
                          </span>
                        </p>
                      </div>
                      <button
                        onClick={() => void refreshAll()}
                        className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-slateSurface px-4 py-2 text-xs text-ice hover:bg-white/10"
                      >
                        <RefreshCw className="h-3.5 w-3.5" />
                        Refresh
                      </button>
                    </div>

                    {transfers.length === 0 ? (
                      <div className="rounded-mxLg border border-dashed border-white/15 p-12 text-center">
                        <ArrowDownToLine className="mx-auto mb-3 h-8 w-8 text-mutedMeta" />
                        <p className="text-sm text-mutedMeta">
                          No transfers yet. Hover any remote poster and click the
                          download icon (or select checkboxes for a batch queue).
                        </p>
                      </div>
                    ) : (
                      <div className="space-y-3">
                        {transfers.map((job) => {
                          const pct =
                            job.totalBytes > 0
                              ? Math.min(
                                  100,
                                  (job.downloadedBytes / job.totalBytes) * 100,
                                )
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
                              className="muxy-card-surface border border-white/10 p-4"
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
                                      {isUpload
                                        ? `uploading · ${job.status}`
                                        : job.status}
                                    </span>
                                    <span className="rounded-full bg-obsidian/70 px-2 py-0.5 font-mono text-[10px] text-mutedMeta">
                                      {job.concurrency}x streams
                                    </span>
                                  </div>
                                  <div className="mt-1 text-xs text-mutedMeta">
                                    {isUpload
                                      ? `To ${job.peerName}`
                                      : `From ${job.peerName}`}{" "}
                                    · {formatBytes(job.downloadedBytes)} /{" "}
                                    {formatBytes(job.totalBytes)}
                                    {!isUpload &&
                                      job.totalChunks > 0 &&
                                      ` · ${job.completedChunks}/${job.totalChunks} chunks`}
                                    {job.status === "running" &&
                                      ` · ${formatSpeed(job.speedBps)} · ETA ${formatEta(job.etaSeconds)}`}
                                  </div>
                                  {job.error && (
                                    <div className="mt-1 text-xs text-red-300">
                                      {job.error}
                                    </div>
                                  )}
                                </div>
                                <div className="flex items-center gap-1.5">
                                  {!isUpload && isActive && (
                                    <button
                                      onClick={() =>
                                        void handleTransferAction(job.id, "pause")
                                      }
                                      className="inline-flex items-center gap-1 rounded-full border border-white/15 px-3 py-1 text-xs text-ice hover:bg-white/10"
                                    >
                                      <Pause className="h-3.5 w-3.5" />
                                      Pause
                                    </button>
                                  )}
                                  {canResume && (
                                    <button
                                      onClick={() =>
                                        void handleTransferAction(job.id, "resume")
                                      }
                                      className="inline-flex items-center gap-1 rounded-full bg-accent px-3 py-1 text-xs font-semibold text-accentInk hover:opacity-90"
                                    >
                                      <Play className="h-3.5 w-3.5 fill-current" />
                                      Resume
                                    </button>
                                  )}
                                  {!isUpload && (isActive || canResume) && (
                                    <button
                                      onClick={() =>
                                        void handleTransferAction(job.id, "cancel")
                                      }
                                      className="inline-flex items-center gap-1 rounded-full border border-red-400/20 px-3 py-1 text-xs text-red-300 hover:bg-red-950/40"
                                    >
                                      <X className="h-3.5 w-3.5" />
                                      Cancel
                                    </button>
                                  )}
                                  {(!isActive || isUpload) && (
                                    <button
                                      onClick={() =>
                                        void handleTransferAction(job.id, "remove")
                                      }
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
                                      : job.status === "failed" ||
                                          job.status === "cancelled"
                                        ? "bg-red-400"
                                        : isUpload
                                          ? "bg-sky-400"
                                          : "bg-accent"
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
                  <div className="space-y-6 muxy-enter">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                      <div>
                        <h1 className="text-2xl font-bold">Devices & Pairing</h1>
                        <p className="text-sm text-mutedMeta">
                          Pair Windows, Linux, and Android once over LAN or
                          Tailscale.
                        </p>
                      </div>
                      <div className="flex gap-2">
                        <button
                          onClick={handleGeneratePin}
                          className="inline-flex items-center gap-2 rounded-full bg-accent px-5 py-2 text-xs font-semibold text-accentInk hover:opacity-90"
                        >
                          <QrCode className="h-4 w-4" />
                          Show QR / PIN
                        </button>
                        <button
                          onClick={handlePingPeers}
                          disabled={busy}
                          className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-slateSurface px-4 py-2 text-xs text-ice hover:bg-white/10 disabled:opacity-50"
                        >
                          <RefreshCw className="h-3.5 w-3.5" />
                          Refresh
                        </button>
                      </div>
                    </div>

                    {pairing && (
                      <section className="muxy-card-surface grid gap-6 border border-white/10 p-6 md:grid-cols-[auto_1fr]">
                        <div className="flex items-center justify-center rounded-mx bg-white p-4">
                          <QRCodeSVG value={pairing.qrPayload} size={172} />
                        </div>
                        <div className="space-y-3">
                          <div className="text-xs font-medium uppercase tracking-wider text-mutedMeta">
                            Active Pairing Code (expires in 5 min)
                          </div>
                          <div className="font-mono text-4xl font-bold tracking-[0.25em] text-accent">
                            {pairing.pin}
                          </div>
                          <div className="space-y-1 text-xs text-mutedMeta">
                            <div>
                              Addresses:{" "}
                              <span className="text-ice">
                                {pairing.addresses.join(" · ") ||
                                  `127.0.0.1:${pairing.port}`}
                              </span>
                            </div>
                            <div>
                              Scan the QR code from Muxy Android, or enter the
                              address and 6-digit PIN on the other device.
                            </div>
                          </div>
                        </div>
                      </section>
                    )}

                    <section className="rounded-mxLg border border-white/10 bg-slateSurface p-5">
                      <h2 className="mb-3 text-sm font-semibold">
                        Pair With Another Device
                      </h2>
                      <div className="flex flex-col gap-3 sm:flex-row">
                        <input
                          value={remoteAddr}
                          onChange={(e) => setRemoteAddr(e.target.value)}
                          placeholder="Tailscale or LAN IP (e.g. 100.x.x.x:47820)"
                          className="flex-1 rounded-full border border-white/10 bg-obsidian px-4 py-2 text-xs text-ice placeholder:text-mutedMeta focus:border-accent/50 focus:outline-none"
                        />
                        <input
                          value={remotePin}
                          onChange={(e) =>
                            setRemotePin(
                              e.target.value.replace(/\D/g, "").slice(0, 6),
                            )
                          }
                          placeholder="6-digit PIN"
                          className="w-full rounded-full border border-white/10 bg-obsidian px-4 py-2 font-mono text-xs tracking-widest text-ice placeholder:text-mutedMeta focus:border-accent/50 focus:outline-none sm:w-40"
                        />
                        <button
                          onClick={handlePairRemote}
                          disabled={busy}
                          className="rounded-full bg-ice px-6 py-2 text-xs font-semibold text-obsidian hover:bg-accent hover:text-accentInk disabled:opacity-50"
                        >
                          Pair
                        </button>
                      </div>
                      {pairNotice && (
                        <p className="mt-2 text-xs text-online">{pairNotice}</p>
                      )}
                    </section>

                    <div className="grid gap-3 md:grid-cols-2 lg:grid-cols-3">
                      <div className="muxy-card-surface border border-online/25 p-4">
                        <div className="flex items-start justify-between">
                          <div className="flex items-center gap-3">
                            <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-obsidian text-accent">
                              <PlatformIcon
                                platform={status?.platform ?? "windows"}
                              />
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
                          {status?.localItemCount ?? 0} indexed item(s) ·{" "}
                          <span className="text-ice/80">
                            {status?.downloadDir ?? "Downloads/muxy"}
                          </span>
                        </div>
                      </div>

                      {peers.map((peer) => (
                        <div
                          key={peer.id}
                          className="muxy-card-surface border border-white/10 p-4"
                        >
                          <div className="flex items-start justify-between">
                            <div className="flex items-center gap-3">
                              <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-obsidian text-mutedMeta">
                                <PlatformIcon platform={peer.platform} />
                              </div>
                              <div>
                                <div className="text-sm font-semibold">
                                  {peer.name}
                                </div>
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
                            <span>
                              Last seen {formatRelativeTime(peer.lastSeenMs)}
                            </span>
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

                {/* FOLDERS TAB */}
                {activeTab === "folders" && (
                  <div className="space-y-6 muxy-enter">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                      <div>
                        <h1 className="text-2xl font-bold">Shared Folders</h1>
                        <p className="text-sm text-mutedMeta">
                          Add multiple folders tagged as Movies, Series, Anime, or
                          Personal / Custom.
                        </p>
                      </div>
                      <div className="flex gap-2">
                        <button
                          onClick={() => void handleEnrichMetadata(false)}
                          disabled={enriching}
                          className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-slateSurface px-4 py-2 text-xs text-ice hover:bg-white/10 disabled:opacity-50"
                        >
                          <Sparkles
                            className={`h-3.5 w-3.5 ${
                              enriching ? "animate-pulse" : ""
                            }`}
                          />
                          {enriching ? "Enriching..." : "Fetch Artwork"}
                        </button>
                        <button
                          onClick={handleScan}
                          disabled={busy}
                          className="inline-flex items-center gap-2 rounded-full bg-accent px-5 py-2 text-xs font-semibold text-accentInk hover:opacity-90 disabled:opacity-50"
                        >
                          <RefreshCw
                            className={`h-3.5 w-3.5 ${busy ? "animate-spin" : ""}`}
                          />
                          Scan Now
                        </button>
                      </div>
                    </div>

                    {scanReport && (
                      <div className="rounded-mx border border-white/10 bg-slateSurface px-4 py-3 text-xs text-mutedMeta">
                        Scanned {scanReport.foldersScanned} folder(s) in{" "}
                        <span className="text-ice">{scanReport.durationMs} ms</span>{" "}
                        · {scanReport.addedOrUpdated} updated ·{" "}
                        {scanReport.skippedUnchanged} unchanged ·{" "}
                        {scanReport.removed} removed
                        {scanReport.errors.length > 0 && (
                          <span className="ml-2 text-red-300">
                            ({scanReport.errors.length} error(s))
                          </span>
                        )}
                      </div>
                    )}

                    <section className="muxy-card-surface space-y-3 border border-white/10 p-5">
                      <div className="text-sm font-semibold">Add Folder</div>
                      <div className="grid gap-3 md:grid-cols-[1fr_1.6fr_180px_auto]">
                        <input
                          value={folderLabel}
                          onChange={(e) => setFolderLabel(e.target.value)}
                          placeholder="Label (e.g. Anime)"
                          className="rounded-full border border-white/10 bg-obsidian px-4 py-2 text-xs text-ice placeholder:text-mutedMeta focus:outline-none"
                        />
                        <div className="flex gap-2">
                          <input
                            value={folderPath}
                            onChange={(e) => setFolderPath(e.target.value)}
                            placeholder="D:\Media\Anime"
                            className="flex-1 rounded-full border border-white/10 bg-obsidian px-4 py-2 text-xs text-ice placeholder:text-mutedMeta focus:outline-none"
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
                          className="rounded-full border border-white/10 bg-obsidian px-4 py-2 text-xs text-ice focus:outline-none"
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
                          className="inline-flex items-center justify-center gap-2 rounded-full bg-ice px-5 py-2 text-xs font-semibold text-obsidian hover:bg-accent hover:text-accentInk disabled:opacity-50"
                        >
                          <FolderPlus className="h-4 w-4" />
                          Add
                        </button>
                      </div>
                    </section>

                    <div className="space-y-4">
                      {folders.length === 0 ? (
                        <div className="rounded-mxLg border border-dashed border-white/15 p-10 text-center text-sm text-mutedMeta">
                          No shared folders added yet. Click{" "}
                          <strong>Browse</strong> above to point Muxy at one or
                          more folders.
                        </div>
                      ) : (
                        folders.map((folder) => {
                          const files = catalog.filter(
                            (c) => c.isLocal && c.folderId === folder.id,
                          );
                          return (
                            <div
                              key={folder.id}
                              className="rounded-mx border border-white/10 bg-slateSurface p-4"
                            >
                              <div className="flex flex-wrap items-center justify-between gap-3">
                                <div className="flex items-center gap-3">
                                  <FolderOpen className="h-5 w-5 text-accent" />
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

                {/* SETTINGS TAB */}
                {activeTab === "settings" && (
                  <div className="space-y-6 muxy-enter">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                      <div>
                        <h1 className="text-2xl font-bold">Settings</h1>
                        <p className="text-sm text-mutedMeta">
                          Appearance, local metadata API keys, thumbnails, and
                          library tools.
                        </p>
                      </div>
                      <button
                        onClick={() => setShowThemeLab(true)}
                        className="inline-flex items-center gap-2 rounded-full bg-accent px-5 py-2 text-xs font-semibold text-accentInk hover:opacity-90"
                      >
                        <Palette className="h-4 w-4" />
                        Open UI Lab
                      </button>
                    </div>

                    <section className="muxy-card-surface space-y-4 border border-white/10 p-6">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex items-center gap-2">
                          <Settings className="h-5 w-5 text-accent" />
                          <h2 className="text-base font-semibold">
                            Metadata & Artwork
                          </h2>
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
                        <strong>Anime (AniList GraphQL)</strong> fetches posters,
                        banners, ratings, and overviews with{" "}
                        <strong>zero API key</strong>. For{" "}
                        <strong>Movies & Series</strong>, add your free{" "}
                        <span className="text-ice">TMDB v3 API key</span> below —
                        stored locally in SQLite and ignored by Git.
                      </p>

                      <div className="flex flex-col gap-3 sm:flex-row">
                        <input
                          type="password"
                          value={tmdbKeyInput}
                          onChange={(e) => setTmdbKeyInput(e.target.value)}
                          placeholder={
                            settings?.tmdbConfigured
                              ? "Enter new TMDB key to replace (or blank to clear)"
                              : "Paste your TMDB v3 API key..."
                          }
                          className="flex-1 rounded-full border border-white/10 bg-obsidian px-4 py-2 text-xs text-ice placeholder:text-mutedMeta focus:outline-none"
                        />
                        <button
                          onClick={() => void handleSaveTmdbKey()}
                          disabled={busy}
                          className="rounded-full bg-ice px-5 py-2 text-xs font-semibold text-obsidian hover:bg-accent hover:text-accentInk disabled:opacity-50"
                        >
                          Save Key
                        </button>
                      </div>

                      <div className="flex flex-wrap items-center justify-between gap-3 border-t border-white/10 pt-4">
                        <div className="text-xs text-mutedMeta">
                          Local video thumbnails (<strong>ffmpeg</strong>):{" "}
                          <span
                            className={
                              settings?.ffmpegAvailable
                                ? "text-online"
                                : "text-amber-300"
                            }
                          >
                            {settings?.ffmpegAvailable
                              ? "Detected"
                              : "Not found in PATH"}
                          </span>
                        </div>
                        <div className="flex gap-2">
                          <button
                            onClick={() => void handleEnrichMetadata(false)}
                            disabled={enriching}
                            className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-obsidian/50 px-4 py-2 text-xs text-ice hover:bg-white/10 disabled:opacity-50"
                          >
                            <Sparkles
                              className={`h-3.5 w-3.5 ${
                                enriching ? "animate-pulse" : ""
                              }`}
                            />
                            {enriching ? "Enriching..." : "Enrich Missing"}
                          </button>
                          <button
                            onClick={() => void handleEnrichMetadata(true)}
                            disabled={enriching}
                            className="inline-flex items-center gap-2 rounded-full bg-accent px-4 py-2 text-xs font-semibold text-accentInk hover:opacity-90 disabled:opacity-50"
                          >
                            Refresh All Artwork
                          </button>
                        </div>
                      </div>

                      {enrichReport && (
                        <div className="rounded-mxSm border border-white/10 bg-obsidian/50 px-4 py-3 text-xs text-mutedMeta">
                          Matched{" "}
                          <strong className="text-ice">
                            {enrichReport.enriched}
                          </strong>{" "}
                          · Thumbnails{" "}
                          <strong className="text-ice">
                            {enrichReport.thumbnails}
                          </strong>{" "}
                          · Skipped{" "}
                          <strong className="text-ice">
                            {enrichReport.skipped}
                          </strong>
                          {enrichReport.tmdbKeyMissing && (
                            <span className="ml-2 text-amber-300">
                              (TMDB key missing — skipped Movies/Series lookup)
                            </span>
                          )}
                          {enrichReport.errors.length > 0 && (
                            <div className="mt-1 text-red-300">
                              {enrichReport.errors.slice(0, 3).join(" · ")}
                            </div>
                          )}
                        </div>
                      )}
                    </section>
                  </div>
                )}
              </>
            )}
          </div>
        </main>
      </div>

      {/* Live UI Lab Switcher */}
      {showThemeLab && (
        <ThemeLabDrawer
          prefs={uiPrefs}
          onChange={setUiPrefs}
          onClose={() => setShowThemeLab(false)}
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
