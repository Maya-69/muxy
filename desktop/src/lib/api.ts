import type {
  CatalogEntry,
  DeviceInfo,
  FolderCategory,
  NodeStatus,
  PairingSession,
  ScanReport,
  SharedFolder,
} from "../types/muxy";

function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) {
    throw new Error("Tauri runtime not available (preview mode).");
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
