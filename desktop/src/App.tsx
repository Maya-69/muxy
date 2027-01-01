import { useEffect, useState } from "react";
import {
  ArrowDownToLine,
  FolderOpen,
  HardDrive,
  Laptop,
  Play,
  Search,
  Share2,
  Smartphone,
  WifiOff,
} from "lucide-react";
import type { MediaCardItem, NodeStatus, SharedDevice } from "./types/muxy";

type NavTab = "home" | "movies" | "series" | "anime" | "folders" | "devices";

const NAV_ITEMS: { id: NavTab; label: string }[] = [
  { id: "home", label: "Home" },
  { id: "movies", label: "Movies" },
  { id: "series", label: "Series" },
  { id: "anime", label: "Anime" },
  { id: "folders", label: "Folders" },
  { id: "devices", label: "Devices" },
];

const PLACEHOLDER_DEVICES: SharedDevice[] = [
  {
    id: "dev-win",
    name: "This PC",
    platform: "windows",
    online: true,
    lastSeenLabel: "Active now",
    address: "127.0.0.1:47820",
  },
  {
    id: "dev-android",
    name: "Android Phone",
    platform: "android",
    online: false,
    lastSeenLabel: "Pairing ready (Phase 1)",
    address: "Tailscale pending",
  },
  {
    id: "dev-linux",
    name: "Linux Box",
    platform: "linux",
    online: false,
    lastSeenLabel: "Pairing ready (Phase 1)",
    address: "Tailscale pending",
  },
];

const SAMPLE_ITEMS: MediaCardItem[] = [
  {
    id: "sample-1",
    title: "Add Your First Media Folder",
    category: "movies",
    year: 2027,
    overview:
      "Muxy Phase 0 bootstrap is ready. In Phase 1 you'll pair devices with a 6-digit PIN or QR code and index Movies, Series, Anime, and Personal folders.",
    genres: ["Lossless Direct Play", "Tailscale Ready", "BLAKE3 Resume"],
    deviceName: "This PC",
    online: true,
  },
  {
    id: "sample-2",
    title: "Offline Device Preview",
    category: "anime",
    year: 2026,
    overview:
      "Media hosted only on unreachable machines renders blurred and grayscale with a disabled Watch pill.",
    genres: ["Anime", "ASS Subtitles"],
    deviceName: "Linux Box",
    online: false,
    lastSeenLabel: "Offline",
  },
];

export default function App() {
  const [activeTab, setActiveTab] = useState<NavTab>("home");
  const [status, setStatus] = useState<NodeStatus | null>(null);
  const [selected, setSelected] = useState<MediaCardItem>(SAMPLE_ITEMS[0]);

  useEffect(() => {
    let cancelled = false;
    async function loadStatus() {
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        const result = await invoke<NodeStatus>("get_node_status");
        if (!cancelled) setStatus(result);
      } catch {
        // Running inside browser dev server without Tauri runtime
      }
    }
    loadStatus();
    return () => {
      cancelled = true;
    };
  }, []);

  return (
    <div className="min-h-screen bg-obsidian text-ice">
      {/* Top Navigation */}
      <header className="sticky top-0 z-20 flex items-center justify-between border-b border-white/5 bg-obsidian/85 px-6 py-4 backdrop-blur-md">
        <div className="flex items-center gap-8">
          <span className="text-lg font-semibold tracking-tight text-ice">
            muxy
          </span>
          <nav className="hidden items-center gap-1 md:flex">
            {NAV_ITEMS.map((item) => {
              const active = activeTab === item.id;
              return (
                <button
                  key={item.id}
                  onClick={() => setActiveTab(item.id)}
                  className={`rounded-full px-3.5 py-1.5 text-sm transition ${
                    active
                      ? "bg-ice text-obsidian font-medium"
                      : "text-mutedMeta hover:text-ice"
                  }`}
                >
                  {item.label}
                </button>
              );
            })}
          </nav>
        </div>

        <div className="flex items-center gap-3">
          <button
            className="flex items-center gap-2 rounded-full border border-white/10 bg-slateSurface/80 px-3.5 py-1.5 text-sm text-mutedMeta hover:border-white/20 hover:text-ice"
            title="Search library (Phase 2)"
          >
            <Search className="h-4 w-4" />
            <span className="hidden sm:inline">Search</span>
          </button>
          <div className="flex items-center gap-2 rounded-full border border-white/10 bg-slateSurface px-3 py-1.5 text-xs">
            <span className="h-2 w-2 rounded-full bg-online" />
            <span>{status ? `Port ${status.listenPort}` : "UI Preview"}</span>
          </div>
        </div>
      </header>

      <main className="mx-auto max-w-7xl space-y-8 px-6 py-6">
        {/* Hero / Detail Spotlight (mirrors Reference #2 + #3) */}
        <section className="relative overflow-hidden rounded-3xl border border-white/10 bg-slateSurface">
          <div className="muxy-hero-fade px-8 py-12 md:px-12 md:py-16">
            <div className="mb-4 flex flex-wrap items-center gap-2">
              <span className="rounded-full bg-white/10 px-3 py-1 text-xs font-medium uppercase tracking-wider text-ice">
                {selected.category}
              </span>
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
                  : `Offline · ${selected.deviceName}`}
              </span>
            </div>

            <h1 className="max-w-2xl text-3xl font-bold tracking-tight md:text-5xl">
              {selected.title}
            </h1>
            <p className="mt-4 max-w-xl text-sm leading-relaxed text-mutedMeta md:text-base">
              {selected.overview}
            </p>

            <div className="mt-6 flex flex-wrap items-center gap-2">
              {selected.genres.map((genre) => (
                <span
                  key={genre}
                  className="rounded-full border border-white/10 bg-obsidian/50 px-3 py-1 text-xs text-mutedMeta"
                >
                  {genre}
                </span>
              ))}
            </div>

            <div className="mt-8 flex flex-wrap items-center gap-3">
              <button
                disabled={!selected.online}
                className={`inline-flex items-center gap-2 rounded-full px-6 py-2.5 text-sm font-semibold transition ${
                  selected.online
                    ? "bg-ice text-obsidian hover:bg-white"
                    : "cursor-not-allowed bg-white/10 text-mutedMeta"
                }`}
              >
                <Play className="h-4 w-4 fill-current" />
                {selected.online ? "Watch" : "Device Offline"}
              </button>
              <button className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-obsidian/40 px-5 py-2.5 text-sm text-ice hover:bg-white/10">
                <ArrowDownToLine className="h-4 w-4" />
                Download
              </button>
              <button className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-obsidian/40 px-5 py-2.5 text-sm text-ice hover:bg-white/10">
                <Share2 className="h-4 w-4" />
                Share Link
              </button>
              <button className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-obsidian/40 px-5 py-2.5 text-sm text-ice hover:bg-white/10">
                <FolderOpen className="h-4 w-4" />
                Open Folder
              </button>
            </div>
          </div>
        </section>

        {/* Devices Row */}
        <section className="space-y-3">
          <div className="flex items-center justify-between">
            <h2 className="text-lg font-semibold">Devices</h2>
            <span className="text-xs text-mutedMeta">
              Tailscale mesh transport (v1)
            </span>
          </div>
          <div className="grid gap-3 md:grid-cols-3">
            {PLACEHOLDER_DEVICES.map((device) => (
              <div
                key={device.id}
                className="flex items-center justify-between rounded-2xl border border-white/10 bg-slateCard/80 p-4"
              >
                <div className="flex items-center gap-3">
                  <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-obsidian/70 text-mutedMeta">
                    {device.platform === "android" ? (
                      <Smartphone className="h-5 w-5" />
                    ) : device.platform === "linux" ? (
                      <HardDrive className="h-5 w-5" />
                    ) : (
                      <Laptop className="h-5 w-5" />
                    )}
                  </div>
                  <div>
                    <div className="text-sm font-medium text-ice">
                      {device.name}
                    </div>
                    <div className="text-xs text-mutedMeta">
                      {device.lastSeenLabel}
                    </div>
                  </div>
                </div>
                <span
                  className={`h-2.5 w-2.5 rounded-full ${
                    device.online ? "bg-online" : "bg-offline"
                  }`}
                />
              </div>
            ))}
          </div>
        </section>

        {/* State Preview Row (Online vs Offline card treatment) */}
        <section className="space-y-3">
          <h2 className="text-lg font-semibold">Card State Preview</h2>
          <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
            {SAMPLE_ITEMS.map((item) => (
              <button
                key={item.id}
                onClick={() => setSelected(item)}
                className="group relative overflow-hidden rounded-2xl border border-white/10 bg-slateCard text-left transition hover:border-white/25"
              >
                <div className="relative h-48 w-full overflow-hidden">
                  <div
                    className={`h-full w-full bg-gradient-to-br from-slateSurface via-[#2b3945] to-[#11171d] ${
                      item.online ? "" : "muxy-offline-poster"
                    }`}
                  />
                  {!item.online && (
                    <div className="absolute inset-0 flex items-center justify-center p-3">
                      <span className="inline-flex items-center gap-1.5 rounded-full bg-obsidian/80 px-3 py-1 text-xs font-medium text-ice backdrop-blur-sm">
                        <WifiOff className="h-3.5 w-3.5" />
                        Offline · {item.deviceName}
                      </span>
                    </div>
                  )}
                </div>
                <div className="p-3.5">
                  <div className="truncate text-sm font-medium text-ice">
                    {item.title}
                  </div>
                  <div className="mt-1 flex items-center justify-between text-xs text-mutedMeta">
                    <span>{item.deviceName}</span>
                    <span>{item.year}</span>
                  </div>
                </div>
              </button>
            ))}
          </div>
        </section>
      </main>
    </div>
  );
}
