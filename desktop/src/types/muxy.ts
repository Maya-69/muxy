export type Platform = "windows" | "linux" | "android";
export type FolderCategory = "movies" | "series" | "anime" | "personal";

export interface NodeStatus {
  app: string;
  version: string;
  protocolVersion: number;
  deviceId: string;
  deviceName: string;
  platform: Platform;
  listenPort: number;
  downloadDir: string;
  tailscaleIp: string | null;
  lanIps: string[];
  tmdbConfigured: boolean;
  peerCount: number;
  onlinePeerCount: number;
  localItemCount: number;
}

export interface DeviceInfo {
  id: string;
  name: string;
  platform: Platform;
  online: boolean;
  lastSeenMs: number;
  addresses: string[];
  canHost: boolean;
  version: string;
}

export interface SharedFolder {
  id: string;
  label: string;
  path: string;
  category: FolderCategory;
  itemCount: number;
}

export interface WatchProgress {
  canonicalKey: string;
  positionMs: number;
  durationMs: number;
  watched: boolean;
  updatedAtMs: number;
  updatedByDeviceId: string;
}

export interface SubtitleTrack {
  id: string;
  label: string;
  format: string;
  path: string;
}

export interface PlaybackSource {
  itemId: string;
  canonicalKey: string;
  title: string;
  streamUrl: string;
  subtitles: SubtitleTrack[];
  positionMs: number;
  durationMs: number;
  isLocal: boolean;
  deviceName: string;
  availableExternalPlayers: string[];
}

export interface CatalogEntry {
  id: string;
  canonicalKey: string;
  folderId: string;
  relativePath: string;
  title: string;
  category: FolderCategory;
  sizeBytes: number;
  mtimeMs: number;
  fastHash: string;
  container?: string;
  updatedAtMs: number;
  year?: number;
  season?: number;
  episode?: number;
  tmdbId?: number;
  anilistId?: number;
  rating?: number;
  overview?: string;
  genres?: string[];
  posterUrl?: string;
  backdropUrl?: string;
  thumbnailUrl?: string;
  matchSource?: string;
  metadataLocked?: boolean;
  deviceId: string;
  deviceName: string;
  devicePlatform: Platform;
  online: boolean;
  lastSeenMs: number;
  isLocal: boolean;
  progress?: WatchProgress;
}

export interface PairingSession {
  pin: string;
  expiresAtMs: number;
  addresses: string[];
  port: number;
  qrPayload: string;
}

export interface ScanReport {
  foldersScanned: number;
  addedOrUpdated: number;
  skippedUnchanged: number;
  removed: number;
  durationMs: number;
  errors: string[];
}

export type TransferStatus =
  | "queued"
  | "running"
  | "paused"
  | "verifying"
  | "completed"
  | "failed"
  | "cancelled";

export interface TransferJob {
  id: string;
  itemId: string;
  canonicalKey: string;
  peerId: string;
  peerName: string;
  fileName: string;
  title: string;
  category: FolderCategory;
  destPath: string;
  partPath: string;
  totalBytes: number;
  chunkSize: number;
  totalChunks: number;
  completedChunks: number;
  downloadedBytes: number;
  speedBps: number;
  etaSeconds: number | null;
  status: TransferStatus;
  error?: string;
  createdAtMs: number;
  updatedAtMs: number;
  concurrency: number;
  expectedFastHash: string;
  direction?: "download" | "upload";
}

export interface MetadataCandidate {
  source: string;
  externalId: number;
  title: string;
  year?: number;
  rating?: number;
  overview?: string;
  genres: string[];
  posterUrl?: string;
  backdropUrl?: string;
}

export interface EnrichReport {
  enriched: number;
  thumbnails: number;
  skipped: number;
  tmdbKeyMissing: boolean;
  ffmpegAvailable: boolean;
  errors: string[];
}

export interface AdvancedSettings {
  downloadDir: string;
  transferStreams: number;
  streamChunkKib: number;
  heartbeatSecs: number;
  mpvHwdec: "auto-safe" | "auto" | "no";
  mpvExtraArgs: string;
  autoPlayNext: boolean;
  autoEnrichOnScan: boolean;
}

export interface MuxySettings {
  deviceName: string;
  downloadDir: string;
  defaultDownloadDir: string;
  tmdbConfigured: boolean;
  tmdbSource: string;
  ffmpegAvailable: boolean;
  advanced: AdvancedSettings;
}

export interface ShowGroup {
  key: string;
  title: string;
  category: FolderCategory;
  lead: CatalogEntry;
  nextEpisode: CatalogEntry;
  episodes: CatalogEntry[];
  seasons: number[];
  online: boolean;
  episodeCount: number;
}

export interface MpvTrack {
  id: number;
  title: string;
  lang?: string;
  codec?: string;
  selected: boolean;
  external: boolean;
}

export interface MpvChapter {
  index: number;
  title: string;
  timeSec: number;
}

export interface MpvState {
  running: boolean;
  mpvAvailable: boolean;
  itemId?: string;
  canonicalKey?: string;
  title?: string;
  deviceName?: string;
  streamUrl?: string;
  paused: boolean;
  positionSec: number;
  durationSec: number;
  volume: number;
  muted: boolean;
  speed: number;
  subDelay: number;
  audioDelay: number;
  hwdec: string;
  audioTracks: MpvTrack[];
  subTracks: MpvTrack[];
  chapters: MpvChapter[];
  error?: string;
}

export type ShareProvider = "tailscale_funnel" | "zrok" | "local_lan";

export interface ShareProviderInfo {
  id: ShareProvider;
  name: string;
  available: boolean;
  active: boolean;
  publicBaseUrl?: string;
  hint?: string;
}

export interface ShareLink {
  token: string;
  itemId: string;
  ownerDeviceId: string;
  title: string;
  fileName: string;
  sizeBytes: number;
  allowDownload: boolean;
  hasPin: boolean;
  provider: ShareProvider;
  publicUrl?: string;
  createdAtMs: number;
  expiresAtMs: number;
  revoked: boolean;
  viewCount: number;
  lastAccessedMs?: number;
}
