import { useEffect, useState } from "react";
import { QRCodeSVG } from "qrcode.react";
import {
  AlertTriangle,
  ArrowLeft,
  FolderOpen,
  HardDrive,
  Laptop,
  Plus,
  QrCode,
  RefreshCw,
  Smartphone,
  Trash2,
  Wifi,
  WifiOff,
  X,
} from "lucide-react";
import { formatBytes, formatRelativeTime, muxyApi } from "../lib/api";
import type {
  CatalogEntry,
  DeviceInfo,
  NodeStatus,
  PairingSession,
  SharedFolder,
} from "../types/muxy";

interface Props {
  status: NodeStatus | null;
  selfFolders: SharedFolder[];
  catalog: CatalogEntry[];
  peers: DeviceInfo[];
  pairing: PairingSession | null;
  pairNotice: string | null;
  busy: boolean;
  onGeneratePin: () => void;
  onPairRemote: (address: string, pin: string) => Promise<void>;
  onPingPeers: () => void;
  onRemovePeer: (peerId: string) => Promise<void>;
}

function PlatformIcon({ platform }: { platform: DeviceInfo["platform"] }) {
  if (platform === "android") return <Smartphone className="h-5 w-5" />;
  if (platform === "linux") return <HardDrive className="h-5 w-5" />;
  return <Laptop className="h-5 w-5" />;
}

export function DevicesView({
  status,
  selfFolders,
  catalog,
  peers,
  pairing,
  pairNotice,
  busy,
  onGeneratePin,
  onPairRemote,
  onPingPeers,
  onRemovePeer,
}: Props) {
  const [selectedDeviceId, setSelectedDeviceId] = useState<string | null>(null);
  const [showAddModal, setShowAddModal] = useState(false);
  const [pairMode, setPairMode] = useState<"qr" | "manual">("qr");
  const [remoteAddr, setRemoteAddr] = useState("");
  const [remotePin, setRemotePin] = useState("");
  const [peerFolders, setPeerFolders] = useState<SharedFolder[]>([]);
  const [loadingFolders, setLoadingFolders] = useState(false);
  const [folderError, setFolderError] = useState<string | null>(null);
  const [confirmRemoveStep, setConfirmRemoveStep] = useState<0 | 1 | 2>(0);

  const isSelfSelected =
    selectedDeviceId !== null && selectedDeviceId === status?.deviceId;
  const selectedPeer =
    !isSelfSelected && selectedDeviceId
      ? peers.find((p) => p.id === selectedDeviceId) ?? null
      : null;

  // Reset folder list & double-confirmation whenever selected device changes
  useEffect(() => {
    setConfirmRemoveStep(0);
    setFolderError(null);
    if (!selectedPeer) {
      setPeerFolders([]);
      return;
    }
    if (!selectedPeer.online) {
      setPeerFolders([]);
      setFolderError("Device is offline — showing cached library items below.");
      return;
    }
    setLoadingFolders(true);
    muxyApi
      .getPeerFolders(selectedPeer.id)
      .then((list) => {
        setPeerFolders(list);
        setFolderError(null);
      })
      .catch((err) => {
        setFolderError(String(err));
        setPeerFolders([]);
      })
      .finally(() => setLoadingFolders(false));
  }, [selectedPeer?.id, selectedPeer?.online]);

  // Auto-generate QR/PIN when opening Add Device in QR mode
  useEffect(() => {
    if (showAddModal && pairMode === "qr" && !pairing) {
      onGeneratePin();
    }
  }, [showAddModal, pairMode, pairing, onGeneratePin]);

  const handleOpenAdd = () => {
    setPairMode("qr");
    setShowAddModal(true);
    onGeneratePin();
  };

  const handleManualPair = async () => {
    await onPairRemote(remoteAddr, remotePin);
    setRemoteAddr("");
    setRemotePin("");
    setShowAddModal(false);
  };

  const handleConfirmDelete = async () => {
    if (!selectedPeer) return;
    await onRemovePeer(selectedPeer.id);
    setConfirmRemoveStep(0);
    setSelectedDeviceId(null);
  };

  // DETAIL VIEW for a clicked device (self OR paired peer)
  if (isSelfSelected || selectedPeer) {
    const devItems = isSelfSelected
      ? catalog.filter((c) => c.isLocal)
      : catalog.filter((c) => c.deviceId === selectedPeer!.id);
    const totalSize = devItems.reduce((acc, i) => acc + i.sizeBytes, 0);
    const foldersToShow = isSelfSelected ? selfFolders : peerFolders;
    const devName = isSelfSelected
      ? `${status?.deviceName ?? "This PC"} (You)`
      : selectedPeer!.name;
    const devPlatform = isSelfSelected
      ? status?.platform ?? "windows"
      : selectedPeer!.platform;
    const devOnline = isSelfSelected ? true : selectedPeer!.online;
    const devAddrs = isSelfSelected
      ? [
          ...(status?.tailscaleIp
            ? [`${status.tailscaleIp}:${status.listenPort}`]
            : []),
          ...(status?.lanIps.map((ip) => `${ip}:${status.listenPort}`) ?? []),
        ]
      : selectedPeer!.addresses;

    return (
      <div className="space-y-6 muxy-enter">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <button
            onClick={() => setSelectedDeviceId(null)}
            className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-slateSurface px-4 py-1.5 text-xs font-medium text-ice hover:bg-white/10"
          >
            <ArrowLeft className="h-3.5 w-3.5" />
            All Devices
          </button>

          <div className="flex items-center gap-2">
            <button
              onClick={onPingPeers}
              disabled={busy}
              className="inline-flex items-center gap-1.5 rounded-full border border-white/15 bg-slateSurface px-4 py-1.5 text-xs text-ice hover:bg-white/10 disabled:opacity-50"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${busy ? "animate-spin" : ""}`} />
              Ping Now
            </button>
            {selectedPeer && (
              <button
                onClick={() => setConfirmRemoveStep(1)}
                className="inline-flex items-center gap-1.5 rounded-full border border-red-400/25 bg-red-950/30 px-4 py-1.5 text-xs font-medium text-red-300 hover:bg-red-950/60"
              >
                <Trash2 className="h-3.5 w-3.5" />
                Remove Device
              </button>
            )}
          </div>
        </div>

        {/* Device Summary Header Card */}
        <section className="muxy-card-surface flex flex-wrap items-center justify-between gap-5 border border-white/10 p-6">
          <div className="flex items-center gap-4">
            <div className="flex h-14 w-14 items-center justify-center rounded-2xl bg-obsidian text-accent">
              <PlatformIcon platform={devPlatform} />
            </div>
            <div>
              <div className="flex flex-wrap items-center gap-2">
                <h1 className="text-xl font-bold text-ice">{devName}</h1>
                <span
                  className={`inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] font-medium ${
                    devOnline
                      ? "bg-online/15 text-online"
                      : "bg-offline/25 text-mutedMeta"
                  }`}
                >
                  {devOnline ? (
                    <Wifi className="h-3 w-3" />
                  ) : (
                    <WifiOff className="h-3 w-3" />
                  )}
                  {devOnline ? "Online" : "Offline"}
                </span>
              </div>
              <div className="mt-1 text-xs text-mutedMeta">
                {devAddrs.join(" · ") || "No address reported"}
              </div>
              {!isSelfSelected && selectedPeer && (
                <div className="mt-0.5 text-[11px] text-mutedMeta">
                  Last seen {formatRelativeTime(selectedPeer.lastSeenMs)} · App v
                  {selectedPeer.version}
                </div>
              )}
            </div>
          </div>

          <div className="flex gap-5 text-right">
            <div>
              <div className="text-lg font-bold text-ice">{devItems.length}</div>
              <div className="text-[11px] text-mutedMeta">Indexed Items</div>
            </div>
            <div>
              <div className="text-lg font-bold text-ice">
                {formatBytes(totalSize)}
              </div>
              <div className="text-[11px] text-mutedMeta">Total Size</div>
            </div>
          </div>
        </section>

        {/* Linked Folders */}
        <section className="space-y-3">
          <h2 className="text-base font-semibold text-ice">Linked Folders</h2>
          {folderError && (
            <div className="rounded-mxSm border border-white/10 bg-slateSurface px-4 py-2.5 text-xs text-mutedMeta">
              {folderError}
            </div>
          )}
          {loadingFolders ? (
            <div className="rounded-mx border border-white/10 bg-slateSurface/50 p-6 text-center text-xs text-mutedMeta">
              Loading folders from {devName}...
            </div>
          ) : foldersToShow.length === 0 ? (
            <div className="rounded-mx border border-dashed border-white/15 p-8 text-center text-xs text-mutedMeta">
              No linked folders reported yet.
            </div>
          ) : (
            <div className="grid gap-3 md:grid-cols-2">
              {foldersToShow.map((f) => (
                <div
                  key={f.id}
                  className="flex items-center gap-3 rounded-mx border border-white/10 bg-slateSurface p-4"
                >
                  <FolderOpen className="h-5 w-5 shrink-0 text-accent" />
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="truncate text-sm font-semibold text-ice">
                        {f.label}
                      </span>
                      <span className="rounded-full bg-white/10 px-2 py-0.5 text-[10px] uppercase tracking-wider text-mutedMeta">
                        {f.category}
                      </span>
                    </div>
                    <div className="truncate text-[11px] text-mutedMeta">
                      {f.path}
                    </div>
                  </div>
                  <span className="shrink-0 rounded-full bg-obsidian/70 px-2.5 py-1 text-[11px] text-ice">
                    {f.itemCount} file(s)
                  </span>
                </div>
              ))}
            </div>
          )}
        </section>

        {/* Double-confirmation Modal for Device Deletion */}
        {confirmRemoveStep > 0 && selectedPeer && (
          <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm">
            <div className="w-full max-w-md space-y-4 rounded-mxLg border border-red-400/25 bg-slateCard p-6 shadow-2xl muxy-enter">
              <div className="flex items-start gap-3">
                <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-red-500/15 text-red-300">
                  <AlertTriangle className="h-5 w-5" />
                </div>
                <div>
                  <h3 className="text-base font-bold text-ice">
                    {confirmRemoveStep === 1
                      ? `Unpair ${selectedPeer.name}?`
                      : `Final Confirmation`}
                  </h3>
                  <p className="mt-1 text-xs leading-relaxed text-mutedMeta">
                    {confirmRemoveStep === 1
                      ? `This revokes access for "${selectedPeer.name}" and removes its remote items from your catalog until you pair again.`
                      : `Are you completely sure you want to permanently remove "${selectedPeer.name}"? You will need a new PIN or QR scan to reconnect.`}
                  </p>
                </div>
              </div>

              <div className="flex justify-end gap-2 pt-2">
                <button
                  onClick={() => setConfirmRemoveStep(0)}
                  className="rounded-full border border-white/15 px-4 py-2 text-xs text-ice hover:bg-white/10"
                >
                  Cancel
                </button>
                {confirmRemoveStep === 1 ? (
                  <button
                    onClick={() => setConfirmRemoveStep(2)}
                    className="rounded-full bg-red-500/80 px-5 py-2 text-xs font-semibold text-white hover:bg-red-500"
                  >
                    Yes, Continue
                  </button>
                ) : (
                  <button
                    onClick={() => void handleConfirmDelete()}
                    className="rounded-full bg-red-600 px-5 py-2 text-xs font-bold text-white hover:bg-red-500"
                  >
                    Permanently Remove
                  </button>
                )}
              </div>
            </div>
          </div>
        )}
      </div>
    );
  }

  // CLEAN PAIRED DEVICES LIST (No giant pairing block!)
  return (
    <div className="space-y-6 muxy-enter">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold tracking-tight">Devices</h1>
          <p className="text-sm text-mutedMeta">
            Click any device to inspect its linked folders, ping status, or
            manage pairing.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <button
            onClick={onPingPeers}
            disabled={busy}
            className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-slateSurface px-4 py-2 text-xs text-ice hover:bg-white/10 disabled:opacity-50"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${busy ? "animate-spin" : ""}`} />
            Ping All
          </button>
          <button
            onClick={handleOpenAdd}
            className="inline-flex items-center gap-1.5 rounded-full bg-ice px-5 py-2 text-xs font-semibold text-obsidian transition hover:bg-accent hover:text-accentInk"
          >
            <Plus className="h-4 w-4" />
            Add Device
          </button>
        </div>
      </div>

      {pairNotice && (
        <div className="rounded-mxSm border border-online/30 bg-online/10 px-4 py-2.5 text-xs text-online">
          {pairNotice}
        </div>
      )}

      <div className="grid gap-3 md:grid-cols-2 lg:grid-cols-3">
        {/* Self Card */}
        <button
          onClick={() => status && setSelectedDeviceId(status.deviceId)}
          className="muxy-card-surface group border border-online/25 p-5 text-left hover:border-online/60"
        >
          <div className="flex items-start justify-between">
            <div className="flex items-center gap-3">
              <div className="flex h-11 w-11 items-center justify-center rounded-xl bg-obsidian text-accent">
                <PlatformIcon platform={status?.platform ?? "windows"} />
              </div>
              <div className="min-w-0">
                <div className="truncate text-sm font-semibold text-ice">
                  {status?.deviceName ?? "This PC"}{" "}
                  <span className="text-xs font-normal text-mutedMeta">
                    (You)
                  </span>
                </div>
                <div className="truncate text-xs text-mutedMeta">
                  {status?.tailscaleIp
                    ? `${status.tailscaleIp}:${status.listenPort}`
                    : `Port ${status?.listenPort ?? 47820}`}
                </div>
              </div>
            </div>
            <span className="inline-flex items-center gap-1 rounded-full bg-online/15 px-2.5 py-0.5 text-[11px] font-medium text-online">
              <Wifi className="h-3 w-3" />
              Online
            </span>
          </div>
          <div className="mt-4 flex items-center justify-between text-xs text-mutedMeta">
            <span>{selfFolders.length} linked folder(s)</span>
            <span className="text-ice/80">{status?.localItemCount ?? 0} item(s)</span>
          </div>
        </button>

        {/* Paired Peers */}
        {peers.map((peer) => {
          const itemCount = catalog.filter((c) => c.deviceId === peer.id).length;
          return (
            <button
              key={peer.id}
              onClick={() => setSelectedDeviceId(peer.id)}
              className="muxy-card-surface group border border-white/10 p-5 text-left hover:border-accent/50"
            >
              <div className="flex items-start justify-between">
                <div className="flex items-center gap-3">
                  <div className="flex h-11 w-11 items-center justify-center rounded-xl bg-obsidian text-ice/80 group-hover:text-accent">
                    <PlatformIcon platform={peer.platform} />
                  </div>
                  <div className="min-w-0">
                    <div className="truncate text-sm font-semibold text-ice">
                      {peer.name}
                    </div>
                    <div className="truncate text-xs text-mutedMeta">
                      {peer.addresses[0] ?? "No address"}
                    </div>
                  </div>
                </div>
                <span
                  className={`inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] font-medium ${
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
              <div className="mt-4 flex items-center justify-between text-xs text-mutedMeta">
                <span>Last seen {formatRelativeTime(peer.lastSeenMs)}</span>
                <span className="text-ice/80">{itemCount} item(s)</span>
              </div>
            </button>
          );
        })}

        {peers.length === 0 && (
          <button
            onClick={handleOpenAdd}
            className="flex min-h-[120px] flex-col items-center justify-center gap-2 rounded-mx border border-dashed border-white/15 bg-slateSurface/30 p-5 text-xs text-mutedMeta transition hover:border-accent/50 hover:text-ice"
          >
            <Plus className="h-6 w-6" />
            <span>Add your phone or another PC</span>
          </button>
        )}
      </div>

      {/* ADD DEVICE MODAL (All pairing methods cleanly tucked inside!) */}
      {showAddModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm">
          <div className="w-full max-w-lg overflow-hidden rounded-mxLg border border-white/15 bg-slateCard shadow-2xl muxy-enter">
            <div className="flex items-center justify-between border-b border-white/10 px-6 py-4">
              <div>
                <h2 className="text-base font-bold text-ice">Add Device</h2>
                <p className="text-xs text-mutedMeta">
                  Pair Windows, Linux, or Android over LAN or Tailscale.
                </p>
              </div>
              <button
                onClick={() => setShowAddModal(false)}
                className="rounded-full p-2 text-mutedMeta hover:bg-white/10 hover:text-ice"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="space-y-5 p-6">
              {/* Toggle between QR/PIN and Manual Address */}
              <div className="flex gap-1.5 rounded-full border border-white/10 bg-obsidian p-1">
                <button
                  onClick={() => setPairMode("qr")}
                  className={`flex-1 rounded-full py-2 text-xs font-medium transition ${
                    pairMode === "qr"
                      ? "bg-ice text-obsidian"
                      : "text-mutedMeta hover:text-ice"
                  }`}
                >
                  <QrCode className="mr-1.5 inline h-3.5 w-3.5" />
                  Show QR / PIN
                </button>
                <button
                  onClick={() => setPairMode("manual")}
                  className={`flex-1 rounded-full py-2 text-xs font-medium transition ${
                    pairMode === "manual"
                      ? "bg-ice text-obsidian"
                      : "text-mutedMeta hover:text-ice"
                  }`}
                >
                  Enter Address & PIN
                </button>
              </div>

              {pairMode === "qr" ? (
                <div className="flex flex-col items-center gap-4 text-center">
                  {pairing ? (
                    <>
                      <div className="rounded-mx bg-white p-3.5 shadow-lg">
                        <QRCodeSVG value={pairing.qrPayload} size={184} />
                      </div>
                      <div className="font-mono text-3xl font-bold tracking-[0.28em] text-accent">
                        {pairing.pin}
                      </div>
                      <div className="text-xs text-mutedMeta">
                        {pairing.addresses.join(" · ") ||
                          `127.0.0.1:${pairing.port}`}
                      </div>
                      <button
                        onClick={onGeneratePin}
                        className="inline-flex items-center gap-1.5 rounded-full border border-white/15 px-4 py-1.5 text-xs text-ice hover:bg-white/10"
                      >
                        <RefreshCw className="h-3 w-3" />
                        Generate Fresh Code
                      </button>
                    </>
                  ) : (
                    <div className="py-10 text-xs text-mutedMeta">
                      Generating pairing QR...
                    </div>
                  )}
                </div>
              ) : (
                <div className="space-y-3">
                  <input
                    value={remoteAddr}
                    onChange={(e) => setRemoteAddr(e.target.value)}
                    placeholder="Tailscale or LAN IP (e.g. 100.x.x.x:47820)"
                    className="w-full rounded-full border border-white/10 bg-obsidian px-4 py-2.5 text-xs text-ice placeholder:text-mutedMeta focus:border-accent/50 focus:outline-none"
                  />
                  <input
                    value={remotePin}
                    onChange={(e) =>
                      setRemotePin(
                        e.target.value.replace(/\D/g, "").slice(0, 6),
                      )
                    }
                    placeholder="6-digit PIN"
                    className="w-full rounded-full border border-white/10 bg-obsidian px-4 py-2.5 font-mono text-xs tracking-widest text-ice placeholder:text-mutedMeta focus:border-accent/50 focus:outline-none"
                  />
                  <button
                    onClick={() => void handleManualPair()}
                    disabled={busy || !remoteAddr.trim() || remotePin.length !== 6}
                    className="w-full rounded-full bg-ice py-2.5 text-xs font-semibold text-obsidian transition hover:bg-accent hover:text-accentInk disabled:opacity-45"
                  >
                    Pair Device
                  </button>
                </div>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
