import {
  ArrowDownToLine,
  ChevronLeft,
  ChevronRight,
  FolderOpen,
  Play,
  Share2,
  Sparkles,
  Star,
  WifiOff,
} from "lucide-react";
import {
  formatBytes,
  formatDuration,
  formatRelativeTime,
} from "../lib/api";
import type { HeroLayout } from "../styles/themes";
import type { CatalogEntry } from "../types/muxy";

interface Props {
  items: CatalogEntry[];
  activeIndex: number;
  layout: HeroLayout;
  onIndexChange: (next: number) => void;
  onWatch: (entry: CatalogEntry) => void;
  onDownload: (entry: CatalogEntry) => void;
  onFixMatch: (entry: CatalogEntry) => void;
  onShare: (entry: CatalogEntry) => void;
  onOpenFolders: () => void;
}

export function HeroCarousel({
  items,
  activeIndex,
  layout,
  onIndexChange,
  onWatch,
  onDownload,
  onFixMatch,
  onShare,
  onOpenFolders,
}: Props) {
  if (layout === "compact") return null;

  const pool = items.slice(0, 8);
  const idx = pool.length > 0 ? activeIndex % pool.length : 0;
  const current = pool[idx] ?? null;

  if (!current) {
    return (
      <section className="relative overflow-hidden rounded-mxLg border border-white/10 bg-slateSurface px-8 py-12 muxy-enter">
        <div
          className="muxy-player-ambient-backdrop"
          style={{
            background:
              "radial-gradient(circle at 20% 30%, rgb(var(--mx-glow-a) / 0.25), transparent 55%), radial-gradient(circle at 80% 70%, rgb(var(--mx-glow-b) / 0.22), transparent 55%)",
          }}
        />
        <div className="relative max-w-xl space-y-3">
          <span className="inline-flex items-center gap-1.5 rounded-full bg-white/10 px-3 py-1 text-[11px] font-medium uppercase tracking-wider text-accent">
            Muxy Library
          </span>
          <h1 className="text-3xl font-bold tracking-tight text-ice md:text-4xl">
            Stream & transfer across every device.
          </h1>
          <p className="text-sm leading-relaxed text-mutedMeta">
            Add your Movies, Series, Anime, or Personal folders to index them
            locally, or pair a Windows, Linux, or Android peer over LAN or
            Tailscale.
          </p>
          <div className="pt-2">
            <button
              onClick={onOpenFolders}
              className="inline-flex items-center gap-2 rounded-full bg-ice px-5 py-2.5 text-sm font-semibold text-obsidian transition hover:bg-accent hover:text-accentInk"
            >
              <FolderOpen className="h-4 w-4" />
              Add Shared Folders
            </button>
          </div>
        </div>
      </section>
    );
  }

  const next1 = pool.length > 1 ? pool[(idx + 1) % pool.length] : null;
  const next2 = pool.length > 2 ? pool[(idx + 2) % pool.length] : null;
  const heroArt =
    current.backdropUrl || current.posterUrl || current.thumbnailUrl;
  const resumeReady =
    current.progress &&
    !current.progress.watched &&
    current.progress.positionMs > 5000;

  const go = (delta: number) => {
    if (pool.length <= 1) return;
    onIndexChange((idx + delta + pool.length) % pool.length);
  };

  return (
    <section className="relative muxy-enter">
      {/* Subtle hero color spill behind the stage */}
      {heroArt && current.online && (
        <div
          className="pointer-events-none absolute -inset-x-6 -inset-y-4 -z-10 overflow-hidden rounded-[36px] opacity-35 blur-3xl transition-opacity duration-700"
          style={{
            backgroundImage: `url("${heroArt}")`,
            backgroundSize: "cover",
            backgroundPosition: "center",
            opacity: "calc(var(--mx-ambient-opacity) * 0.45)",
          }}
        />
      )}

      <div className="flex items-stretch gap-4">
        {/* Main Hero Card */}
        <div className="group relative min-h-[290px] flex-1 overflow-hidden rounded-mxLg border border-white/10 bg-slateCard shadow-2xl md:min-h-[340px]">
          {heroArt ? (
            <img
              key={current.id}
              src={heroArt}
              alt={current.title}
              className={`absolute inset-0 h-full w-full object-cover transition duration-700 ease-out group-hover:scale-[1.02] ${
                current.online ? "" : "muxy-offline-poster"
              }`}
            />
          ) : (
            <div className="absolute inset-0 bg-gradient-to-br from-slateCard via-slateSurface to-obsidian" />
          )}

          {/* Smooth dark vignette so text stays razor sharp */}
          <div className="muxy-hero-vignette absolute inset-0" />

          {/* Content Overlay */}
          <div className="relative flex h-full min-h-[290px] flex-col justify-between p-6 md:min-h-[340px] md:p-8">
            {/* Top-left frosted metadata chips (Ref #1) */}
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex flex-wrap items-center gap-1.5">
                {current.progress && current.progress.durationMs > 0 && (
                  <span className="rounded-full bg-obsidian/55 px-3 py-1 text-[11px] font-medium text-ice backdrop-blur-md">
                    {formatDuration(current.progress.durationMs)}
                  </span>
                )}
                {current.genres?.slice(0, 2).map((g) => (
                  <span
                    key={g}
                    className="rounded-full bg-obsidian/55 px-3 py-1 text-[11px] font-medium text-ice/95 backdrop-blur-md"
                  >
                    {g}
                  </span>
                ))}
                <span className="rounded-full bg-obsidian/55 px-3 py-1 text-[11px] font-medium capitalize text-ice/90 backdrop-blur-md">
                  {current.category}
                </span>
                {current.year && (
                  <span className="rounded-full bg-obsidian/55 px-3 py-1 text-[11px] font-medium text-ice/90 backdrop-blur-md">
                    {current.year}
                  </span>
                )}
                {current.rating && (
                  <span className="inline-flex items-center gap-1 rounded-full bg-obsidian/65 px-2.5 py-1 text-[11px] font-semibold text-accent backdrop-blur-md">
                    <Star className="h-3 w-3 fill-current" />
                    {current.rating.toFixed(1)}
                  </span>
                )}
                <span
                  className={`inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-medium backdrop-blur-md ${
                    current.online
                      ? "bg-online/15 text-online"
                      : "bg-obsidian/75 text-mutedMeta"
                  }`}
                >
                  {current.online ? (
                    <span className="h-1.5 w-1.5 rounded-full bg-online" />
                  ) : (
                    <WifiOff className="h-3 w-3" />
                  )}
                  {current.online
                    ? current.deviceName
                    : `Offline · ${current.deviceName} · ${formatRelativeTime(current.lastSeenMs)}`}
                </span>
              </div>

              {pool.length > 1 && (
                <div className="flex items-center gap-1.5">
                  <button
                    onClick={() => go(-1)}
                    className="flex h-8 w-8 items-center justify-center rounded-full border border-white/15 bg-obsidian/50 text-ice backdrop-blur-md transition hover:bg-ice hover:text-obsidian"
                    aria-label="Previous featured item"
                  >
                    <ChevronLeft className="h-4 w-4" />
                  </button>
                  <button
                    onClick={() => go(1)}
                    className="flex h-8 w-8 items-center justify-center rounded-full border border-white/15 bg-obsidian/50 text-ice backdrop-blur-md transition hover:bg-ice hover:text-obsidian"
                    aria-label="Next featured item"
                  >
                    <ChevronRight className="h-4 w-4" />
                  </button>
                </div>
              )}
            </div>

            {/* Bottom bar: Play button + title (left) and action circles (right) */}
            <div className="flex flex-wrap items-end justify-between gap-4 pt-10">
              <div className="flex max-w-xl items-center gap-4">
                <button
                  disabled={!current.online}
                  onClick={() => onWatch(current)}
                  title={
                    current.online
                      ? resumeReady
                        ? `Resume from ${formatDuration(current.progress!.positionMs)}`
                        : "Watch now"
                      : "Device is offline"
                  }
                  className={`flex h-14 w-14 shrink-0 items-center justify-center rounded-full shadow-lg transition duration-200 ${
                    current.online
                      ? "bg-ice/90 text-obsidian backdrop-blur-md hover:scale-105 hover:bg-accent hover:text-accentInk"
                      : "cursor-not-allowed bg-white/15 text-mutedMeta"
                  }`}
                >
                  <Play className="ml-0.5 h-6 w-6 fill-current" />
                </button>
                <div className="min-w-0">
                  <h1 className="truncate text-2xl font-bold tracking-tight text-ice md:text-3xl">
                    {current.title}
                  </h1>
                  <p className="mt-1 line-clamp-2 text-xs text-ice/75 md:text-[13px]">
                    {current.overview ||
                      `${
                        current.season != null && current.episode != null
                          ? `S${String(current.season).padStart(2, "0")}E${String(current.episode).padStart(2, "0")} · `
                          : ""
                      }${formatBytes(current.sizeBytes)} · ${
                        current.container?.toUpperCase() ?? "VIDEO"
                      } · ${current.online ? "Direct Play Ready" : "Machine Offline"}`}
                  </p>
                </div>
              </div>

              <div className="flex items-center gap-2">
                {!current.isLocal && current.online && (
                  <button
                    onClick={() => onDownload(current)}
                    title="Download to Downloads/muxy"
                    className="flex h-10 w-10 items-center justify-center rounded-full border border-white/15 bg-obsidian/55 text-ice backdrop-blur-md transition hover:border-accent/50 hover:bg-accent hover:text-accentInk"
                  >
                    <ArrowDownToLine className="h-4 w-4" />
                  </button>
                )}
                <button
                  onClick={() => onFixMatch(current)}
                  title="Fix Metadata Match"
                  className="flex h-10 w-10 items-center justify-center rounded-full border border-white/15 bg-obsidian/55 text-ice backdrop-blur-md transition hover:bg-white/20"
                >
                  <Sparkles className="h-4 w-4" />
                </button>
                <button
                  onClick={() => onShare(current)}
                  title="Create Temporary Share Link"
                  className="flex h-10 w-10 items-center justify-center rounded-full border border-white/15 bg-obsidian/55 text-ice/85 backdrop-blur-md transition hover:border-accent/50 hover:bg-accent hover:text-accentInk"
                >
                  <Share2 className="h-4 w-4" />
                </button>
              </div>
            </div>
          </div>
        </div>

        {/* Peeking stacked cards (Ref #1 Carousel mode) */}
        {layout === "carousel" && next1 && (
          <div className="relative hidden w-36 shrink-0 xl:flex">
            {next2 && (
              <button
                onClick={() => onIndexChange((idx + 2) % pool.length)}
                className="absolute inset-y-6 right-0 w-24 overflow-hidden rounded-mx border border-white/10 bg-slateCard opacity-45 shadow-xl transition hover:opacity-75"
                title={next2.title}
              >
                {next2.posterUrl || next2.thumbnailUrl ? (
                  <img
                    src={next2.posterUrl || next2.thumbnailUrl}
                    alt={next2.title}
                    className={`h-full w-full object-cover ${
                      next2.online ? "" : "muxy-offline-poster"
                    }`}
                  />
                ) : null}
              </button>
            )}
            <button
              onClick={() => onIndexChange((idx + 1) % pool.length)}
              className="relative z-10 my-2 w-28 overflow-hidden rounded-mx border border-white/15 bg-slateCard shadow-2xl transition duration-300 hover:scale-[1.03]"
              title={`Up next: ${next1.title}`}
            >
              {next1.posterUrl || next1.thumbnailUrl ? (
                <img
                  src={next1.posterUrl || next1.thumbnailUrl}
                  alt={next1.title}
                  className={`h-full w-full object-cover ${
                    next1.online ? "" : "muxy-offline-poster"
                  }`}
                />
              ) : (
                <div className="flex h-full w-full items-center justify-center bg-gradient-to-br from-slateCard to-obsidian p-2 text-center text-[11px] text-mutedMeta">
                  {next1.title}
                </div>
              )}
              <div className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/85 via-black/35 to-transparent p-2.5 text-left">
                <div className="truncate text-[11px] font-semibold text-white">
                  {next1.title}
                </div>
              </div>
            </button>
          </div>
        )}
      </div>

      {/* Pagination dots */}
      {pool.length > 1 && (
        <div className="mt-3 flex items-center justify-end gap-1.5 pr-1">
          {pool.map((p, i) => (
            <button
              key={p.id}
              onClick={() => onIndexChange(i)}
              aria-label={`Show ${p.title}`}
              className={`h-1.5 rounded-full transition-all duration-300 ${
                i === idx
                  ? "w-6 bg-ice"
                  : "w-1.5 bg-white/25 hover:bg-white/50"
              }`}
            />
          ))}
        </div>
      )}
    </section>
  );
}
