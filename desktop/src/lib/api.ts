import type {
  AdvancedSettings,
  CatalogEntry,
  DeviceInfo,
  EnrichReport,
  FolderCategory,
  MetadataCandidate,
  MpvState,
  MuxySettings,
  NodeStatus,
  PairingSession,
  PlaybackSource,
  ScanReport,
  ShareLink,
  ShareProvider,
  ShareProviderInfo,
  SharedFolder,
  ShowGroup,
  TransferJob,
  WatchProgress,
} from "../types/muxy";

function isTauri(): boolean {
  if (typeof window === "undefined") return false;
  return Boolean(
    (globalThis as { isTauri?: boolean }).isTauri ||
      "__TAURI_INTERNALS__" in window,
  );
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) {
    throw new Error(
      "Tauri runtime not available — open the native Muxy desktop window launched by `npm.cmd run tauri dev` (not localhost:1420 in a browser).",
    );
  }
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

export const muxyApi = {
  isTauri,
  getNodeStatus: () => call<NodeStatus>("get_node_status"),
  listFolders: () => call<SharedFolder[]>("list_folders"),
  addFolder: (label: string, path: string, category: FolderCategory) =>
    call<SharedFolder>("add_folder", { label, path, category }),
  removeFolder: (folderId: string) =>
    call<void>("remove_folder", { folderId }),
  scanFolders: () => call<ScanReport>("scan_folders"),
  listCatalog: () => call<CatalogEntry[]>("list_catalog"),
  listPeers: () => call<DeviceInfo[]>("list_peers"),
  createPairingSession: () => call<PairingSession>("create_pairing_session"),
  pairWithPeer: (address: string, pin: string) =>
    call<DeviceInfo>("pair_with_peer", { address, pin }),
  removePeer: (peerId: string) => call<void>("remove_peer", { peerId }),
  pingPeers: () => call<DeviceInfo[]>("ping_peers"),
  setDeviceName: (name: string) => call<void>("set_device_name", { name }),
  getPlaybackSource: (itemId: string, deviceId: string) =>
    call<PlaybackSource>("get_playback_source", { itemId, deviceId }),
  saveWatchProgress: (
    canonicalKey: string,
    positionMs: number,
    durationMs: number,
  ) =>
    call<WatchProgress>("save_watch_progress", {
      canonicalKey,
      positionMs: Math.floor(positionMs),
      durationMs: Math.floor(durationMs),
    }),
  openExternalPlayer: (
    player: string,
    streamUrl: string,
    startMs: number,
    title: string,
  ) =>
    call<void>("open_external_player", {
      player,
      streamUrl,
      startMs: Math.floor(startMs),
      title,
    }),
  getLocalStreamToken: () => call<string>("get_local_stream_token"),
  listTransfers: () => call<TransferJob[]>("list_transfers"),
  enqueueTransfer: (itemId: string, deviceId: string) =>
    call<TransferJob>("enqueue_transfer", { itemId, deviceId }),
  pauseTransfer: (jobId: string) => call<void>("pause_transfer", { jobId }),
  resumeTransfer: (jobId: string) => call<void>("resume_transfer", { jobId }),
  cancelTransfer: (jobId: string) => call<void>("cancel_transfer", { jobId }),
  removeTransfer: (jobId: string) => call<void>("remove_transfer", { jobId }),
  getSettings: () => call<MuxySettings>("get_settings"),
  setDownloadDir: (path: string) => call<string>("set_download_dir", { path }),
  resetDownloadDir: () => call<string>("reset_download_dir"),
  saveAdvancedSettings: (settings: AdvancedSettings) =>
    call<AdvancedSettings>("save_advanced_settings", { settings }),
  resetAdvancedSettings: () => call<AdvancedSettings>("reset_advanced_settings"),
  setTmdbApiKey: (apiKey: string) =>
    call<void>("set_tmdb_api_key", { apiKey }),
  enrichMetadata: (force?: boolean) =>
    call<EnrichReport>("enrich_metadata", { force: Boolean(force) }),
  searchMetadataMatches: (
    query: string,
    category: FolderCategory,
    year?: number,
  ) =>
    call<MetadataCandidate[]>("search_metadata_matches", {
      query,
      category,
      year: year ?? null,
    }),
  applyMetadataMatch: (
    itemId: string,
    candidate: MetadataCandidate,
    season?: number,
    episode?: number,
  ) =>
    call<void>("apply_metadata_match", {
      itemId,
      candidate,
      season: season ?? null,
      episode: episode ?? null,
    }),
  clearMetadataMatch: (itemId: string) =>
    call<void>("clear_metadata_match", { itemId }),
  getShareProviders: () => call<ShareProviderInfo[]>("get_share_providers"),
  createShareLink: (
    itemId: string,
    provider: ShareProvider,
    expiryHours: number,
    allowDownload: boolean,
    pin?: string,
  ) =>
    call<ShareLink>("create_share_link", {
      itemId,
      provider,
      expiryHours,
      allowDownload,
      pin: pin && pin.trim().length > 0 ? pin.trim() : null,
    }),
  listShareLinks: () => call<ShareLink[]>("list_share_links"),
  revokeShareLink: (token: string) =>
    call<void>("revoke_share_link", { token }),
  deleteShareLink: (token: string) =>
    call<void>("delete_share_link", { token }),
  stopShareTunnel: (provider: ShareProvider) =>
    call<void>("stop_share_tunnel", { provider }),
  getPeerFolders: (peerId: string) =>
    call<SharedFolder[]>("get_peer_folders", { peerId }),
  mpvPlay: (itemId: string, deviceId: string) =>
    call<MpvState>("mpv_play", { itemId, deviceId }),
  mpvStatus: () => call<MpvState>("mpv_status"),
  mpvCommand: (action: string, value?: unknown) =>
    call<MpvState>("mpv_command", { action, value: value ?? null }),
  pickFolder: async (): Promise<string | null> => {
    if (!isTauri()) return null;
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({ directory: true, multiple: false });
    return typeof picked === "string" ? picked : null;
  },
};

export function formatBytes(bytes: number): string {
  if (bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const idx = Math.min(
    Math.floor(Math.log(bytes) / Math.log(1024)),
    units.length - 1,
  );
  const val = bytes / Math.pow(1024, idx);
  return `${val >= 100 || idx === 0 ? val.toFixed(0) : val.toFixed(1)} ${units[idx]}`;
}

export function formatRelativeTime(ms: number): string {
  if (!ms) return "Never";
  const diffSec = Math.max(0, Math.floor((Date.now() - ms) / 1000));
  if (diffSec < 15) return "Just now";
  if (diffSec < 60) return `${diffSec}s ago`;
  const diffMin = Math.floor(diffSec / 60);
  if (diffMin < 60) return `${diffMin}m ago`;
  const diffHr = Math.floor(diffMin / 60);
  if (diffHr < 24) return `${diffHr}h ago`;
  return `${Math.floor(diffHr / 24)}d ago`;
}

export function formatDuration(ms: number): string {
  const totalSec = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(totalSec / 3600);
  const m = Math.floor((totalSec % 3600) / 60);
  const s = totalSec % 60;
  if (h > 0) return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  return `${m}:${String(s).padStart(2, "0")}`;
}

export function formatSpeed(bps: number): string {
  if (bps <= 0) return "0 B/s";
  return `${formatBytes(bps)}/s`;
}

export function formatEta(seconds: number | null): string {
  if (seconds === null || seconds < 0) return "—";
  if (seconds === 0) return "Done";
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = seconds % 60;
  if (h > 0) return `${h}h ${m}m`;
  if (m > 0) return `${m}m ${s}s`;
  return `${s}s`;
}

export function normalizeGroupKey(raw: string): string {
  return raw
    .toLowerCase()
    .replace(/[._\-:!?'",()\[\]]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

export function extractEpisodeNumber(entry: CatalogEntry, fallbackIndex?: number): number | null {
  if (entry.episode != null && entry.episode >= 0) return entry.episode;
  const file = entry.relativePath.split(/[\\/]/).pop() ?? entry.title;
  const se = file.match(/\bS\d{1,2}E(\d{1,4})\b/i);
  if (se) return Number(se[1]);
  const ep = file.match(/\b(?:ep|episode)\s*\.?\s*(\d{1,4})\b/i);
  if (ep) return Number(ep[1]);
  const dash = file.match(/\s-\s(\d{1,4})(?:v\d+)?(?:\s|\(|\[|\.)/);
  if (dash) return Number(dash[1]);
  return fallbackIndex != null ? fallbackIndex + 1 : null;
}

export function extractEpisodeTitle(entry: CatalogEntry): string {
  const file = (entry.relativePath.split(/[\\/]/).pop() ?? "").replace(/\.[^.]+$/, "");
  const epMatch = file.match(/\b(?:ep|episode)\s*\.?\s*\d{1,4}\s*[-–:]\s*(.+)$/i);
  if (epMatch && epMatch[1].trim().length > 0) {
    return epMatch[1]
      .replace(/\[[^\]]*\]|\([^)]*\)/g, "")
      .replace(/\b(1080p|2160p|720p|bluray|web-dl|x265|hevc|dual-audio).*$/i, "")
      .trim();
  }
  const num = extractEpisodeNumber(entry);
  if (num != null) return `Episode ${num}`;
  return entry.title;
}

export function groupCatalogIntoShows(entries: CatalogEntry[]): ShowGroup[] {
  const map = new Map<string, CatalogEntry[]>();
  for (const e of entries) {
    const isPersonal = e.category === "personal";
    const key = isPersonal
      ? `item::${e.id}`
      : `${e.category}::${normalizeGroupKey(e.title)}`;
    const bucket = map.get(key);
    if (bucket) bucket.push(e);
    else map.set(key, [e]);
  }

  const groups: ShowGroup[] = [];
  for (const [key, list] of map.entries()) {
    const sorted = [...list].sort((a, b) => {
      const sa = a.season ?? 0;
      const sb = b.season ?? 0;
      if (sa !== sb) return sa - sb;
      const ea = extractEpisodeNumber(a) ?? 9999;
      const eb = extractEpisodeNumber(b) ?? 9999;
      if (ea !== eb) return ea - eb;
      return a.relativePath.localeCompare(b.relativePath);
    });

    const lead =
      sorted.find((e) => e.online && (e.posterUrl || e.backdropUrl)) ??
      sorted.find((e) => e.posterUrl || e.backdropUrl) ??
      sorted.find((e) => e.online) ??
      sorted[0];

    const nextEpisode =
      sorted.find(
        (e) =>
          e.online &&
          e.progress &&
          !e.progress.watched &&
          e.progress.positionMs > 5000,
      ) ??
      sorted.find((e) => e.online && (!e.progress || !e.progress.watched)) ??
      lead;

    const seasons = [...new Set(sorted.map((e) => e.season ?? 1))].sort((a, b) => a - b);

    groups.push({
      key,
      title: lead.title,
      category: lead.category,
      lead,
      nextEpisode,
      episodes: sorted,
      seasons,
      online: sorted.some((e) => e.online),
      episodeCount: sorted.length,
    });
  }

  return groups;
}
