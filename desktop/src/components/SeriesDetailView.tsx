import { useMemo, useState } from "react";
import {
  ArrowDownToLine,
  ArrowLeft,
  ArrowUpDown,
  Check,
  Film,
  Play,
  Search,
  Share2,
  Sparkles,
  Star,
  WifiOff,
} from "lucide-react";
import {
  extractEpisodeNumber,
  extractEpisodeTitle,
  formatBytes,
  formatDuration,
} from "../lib/api";
import type { CatalogEntry, ShowGroup } from "../types/muxy";

interface Props {
  group: ShowGroup;
  onBack: () => void;
  onPlay: (entry: CatalogEntry, episodeList: CatalogEntry[]) => void;
  onDownload: (entry: CatalogEntry) => void;
  onShare: (entry: CatalogEntry) => void;
  onFixMatch: (entry: CatalogEntry) => void;
}

const PAGE_SIZE = 24;

export function SeriesDetailView({
  group,
  onBack,
  onPlay,
  onDownload,
  onShare,
  onFixMatch,
}: Props) {
  const lead = group.lead;
  const [expandBio, setExpandBio] = useState(false);
  const [selectedSeason, setSelectedSeason] = useState<number | "all">(
    group.seasons.length > 1 ? "all" : group.seasons[0] ?? 1,
  );
  const [epSearch, setEpSearch] = useState("");
  const [reverseOrder, setReverseOrder] = useState(false);
  const [pageIdx, setPageIdx] = useState(0);

  const heroArt = lead.backdropUrl || lead.posterUrl || lead.thumbnailUrl;
  const posterArt = lead.posterUrl || lead.thumbnailUrl || lead.backdropUrl;
  const resumeEntry = group.nextEpisode;
  const resumeReady =
    resumeEntry.progress &&
    !resumeEntry.progress.watched &&
    resumeEntry.progress.positionMs > 5000;

  const filteredEpisodes = useMemo(() => {
    const q = epSearch.trim().toLowerCase();
    const list = group.episodes.filter((ep) => {
      if (selectedSeason !== "all" && (ep.season ?? 1) !== selectedSeason) {
        return false;
      }
      if (!q) return true;
      const num = extractEpisodeNumber(ep);
      const epTitle = extractEpisodeTitle(ep).toLowerCase();
      return (
        epTitle.includes(q) ||
        ep.relativePath.toLowerCase().includes(q) ||
        (num != null && String(num).includes(q))
      );
    });
    return reverseOrder ? [...list].reverse() : list;
  }, [group.episodes, selectedSeason, epSearch, reverseOrder]);

  const totalPages = Math.max(1, Math.ceil(filteredEpisodes.length / PAGE_SIZE));
  const safePage = Math.min(pageIdx, totalPages - 1);
  const pagedEpisodes = filteredEpisodes.slice(
    safePage * PAGE_SIZE,
    (safePage + 1) * PAGE_SIZE,
  );

  return (
    <div className="space-y-6 muxy-enter">
      {/* Full-bleed Backdrop Hero Header (Reference #9) */}
      <section className="relative overflow-hidden rounded-mxLg border border-white/10 bg-slateSurface">
        {heroArt && (
          <img
            src={heroArt}
            alt={group.title}
            className={`absolute inset-0 h-full w-full object-cover object-center ${
              group.online ? "opacity-55" : "muxy-offline-poster opacity-30"
            }`}
          />
        )}
        <div className="absolute inset-0 bg-gradient-to-t from-obsidian via-obsidian/80 to-obsidian/35" />
        <div className="absolute inset-0 bg-gradient-to-r from-obsidian/90 via-obsidian/50 to-transparent" />

        <div className="relative flex flex-col gap-6 p-6 md:flex-row md:items-end md:p-8">
          {/* Compact Left Poster */}
          <div className="hidden h-56 w-40 shrink-0 overflow-hidden rounded-mx border border-white/15 bg-slateCard shadow-2xl md:block">
            {posterArt ? (
              <img
                src={posterArt}
                alt={group.title}
                className={`h-full w-full object-cover ${
                  group.online ? "" : "muxy-offline-poster"
                }`}
              />
            ) : (
              <div className="flex h-full w-full items-center justify-center">
                <Film className="h-10 w-10 text-white/20" />
              </div>
            )}
          </div>

          <div className="min-w-0 flex-1 space-y-3">
            <button
              onClick={onBack}
              className="inline-flex items-center gap-1.5 rounded-full border border-white/15 bg-obsidian/65 px-3.5 py-1.5 text-xs font-medium text-ice backdrop-blur-md transition hover:bg-ice hover:text-obsidian"
            >
              <ArrowLeft className="h-3.5 w-3.5" />
              Back
            </button>

            <h1 className="text-3xl font-extrabold tracking-tight text-ice md:text-4xl">
              {group.title}
            </h1>

            {/* Compact Metadata Pills */}
            <div className="flex flex-wrap items-center gap-2 text-xs">
              {lead.rating && (
                <span className="inline-flex items-center gap-1 rounded-full bg-amber-400/20 px-2.5 py-0.5 font-semibold text-amber-300">
                  <Star className="h-3 w-3 fill-current" />
                  {lead.rating.toFixed(1)}
                </span>
              )}
              {lead.year && (
                <span className="rounded-full bg-white/10 px-2.5 py-0.5 text-ice/90">
                  {lead.year}
                </span>
              )}
              <span className="rounded-full bg-white/10 px-2.5 py-0.5 capitalize text-ice/90">
                {group.category}
              </span>
              {group.episodeCount > 1 && (
                <span className="rounded-full bg-white/10 px-2.5 py-0.5 text-ice/90">
                  {group.episodeCount} Episodes
                </span>
              )}
              <span
                className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 font-medium ${
                  group.online
                    ? "bg-online/15 text-online"
                    : "bg-white/10 text-mutedMeta"
                }`}
              >
                {group.online ? (
                  <span className="h-1.5 w-1.5 rounded-full bg-online" />
                ) : (
                  <WifiOff className="h-3 w-3" />
                )}
                {group.online ? lead.deviceName : `Offline · ${lead.deviceName}`}
              </span>
            </div>

            {/* Genres */}
            {lead.genres && lead.genres.length > 0 && (
              <div className="flex flex-wrap gap-1.5">
                {lead.genres.slice(0, 5).map((g) => (
                  <span
                    key={g}
                    className="rounded-full border border-white/15 bg-black/35 px-2.5 py-0.5 text-[11px] text-ice/80"
                  >
                    {g}
                  </span>
                ))}
              </div>
            )}

            {/* Action Buttons */}
            <div className="flex flex-wrap items-center gap-2.5 pt-2">
              <button
                disabled={!group.online}
                onClick={() => onPlay(resumeEntry, group.episodes)}
                className="inline-flex items-center gap-2 rounded-full bg-ice px-6 py-2.5 text-sm font-bold text-obsidian shadow-lg transition hover:bg-accent hover:text-accentInk disabled:cursor-not-allowed disabled:opacity-45"
              >
                <Play className="h-4 w-4 fill-current" />
                {!group.online
                  ? "Device Offline"
                  : resumeReady
                    ? `Resume Ep ${extractEpisodeNumber(resumeEntry) ?? ""}`
                    : group.episodeCount > 1
                      ? "Watch Now"
                      : "Play Movie"}
              </button>

              {!resumeEntry.isLocal && resumeEntry.online && (
                <button
                  onClick={() => onDownload(resumeEntry)}
                  className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-obsidian/70 px-4 py-2.5 text-xs font-medium text-ice backdrop-blur-md transition hover:border-accent/50 hover:text-accent"
                >
                  <ArrowDownToLine className="h-4 w-4" />
                  Download
                </button>
              )}

              <button
                onClick={() => onShare(resumeEntry)}
                className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-obsidian/70 px-4 py-2.5 text-xs font-medium text-ice backdrop-blur-md transition hover:border-accent/50 hover:text-accent"
              >
                <Share2 className="h-4 w-4" />
                Share
              </button>

              <button
                onClick={() => onFixMatch(lead)}
                className="inline-flex items-center gap-1.5 rounded-full border border-white/15 bg-obsidian/70 px-4 py-2.5 text-xs font-medium text-mutedMeta backdrop-blur-md transition hover:text-ice"
                title="Fix Metadata Match"
              >
                <Sparkles className="h-3.5 w-3.5" />
                Fix Match
              </button>
            </div>
          </div>
        </div>
      </section>

      {/* Collapsible Synopsis */}
      {lead.overview && (
        <section className="px-1">
          <p
            className={`max-w-4xl text-sm leading-relaxed text-mutedMeta ${
              expandBio ? "" : "line-clamp-3"
            }`}
          >
            {lead.overview}
          </p>
          {lead.overview.length > 220 && (
            <button
              onClick={() => setExpandBio((v) => !v)}
              className="mt-1 text-xs font-semibold text-ice hover:text-accent"
            >
              {expandBio ? "Show less" : "Show more"}
            </button>
          )}
        </section>
      )}

      {/* Episodes Grid (Reference #9: range dropdown, search, sort, 2-column cards!) */}
      {group.episodeCount > 1 ? (
        <section className="space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-white/10 pb-3">
            <div className="flex flex-wrap items-center gap-2">
              <span className="rounded-full bg-ice px-4 py-1.5 text-xs font-bold text-obsidian">
                Episodes ({filteredEpisodes.length})
              </span>

              {group.seasons.length > 1 && (
                <select
                  value={selectedSeason}
                  onChange={(e) => {
                    const v = e.target.value;
                    setSelectedSeason(v === "all" ? "all" : Number(v));
                    setPageIdx(0);
                  }}
                  className="rounded-full border border-white/15 bg-slateSurface px-3.5 py-1.5 text-xs text-ice focus:outline-none"
                >
                  <option value="all">All Seasons</option>
                  {group.seasons.map((s) => (
                    <option key={s} value={s}>
                      Season {s}
                    </option>
                  ))}
                </select>
              )}

              {totalPages > 1 && (
                <select
                  value={safePage}
                  onChange={(e) => setPageIdx(Number(e.target.value))}
                  className="rounded-full border border-white/15 bg-slateSurface px-3.5 py-1.5 text-xs text-ice focus:outline-none"
                >
                  {Array.from({ length: totalPages }).map((_, idx) => {
                    const start = idx * PAGE_SIZE + 1;
                    const end = Math.min(filteredEpisodes.length, (idx + 1) * PAGE_SIZE);
                    return (
                      <option key={idx} value={idx}>
                        {start} – {end}
                      </option>
                    );
                  })}
                </select>
              )}
            </div>

            <div className="flex items-center gap-2">
              <div className="relative">
                <Search className="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-mutedMeta" />
                <input
                  value={epSearch}
                  onChange={(e) => {
                    setEpSearch(e.target.value);
                    setPageIdx(0);
                  }}
                  placeholder="Filter episode..."
                  className="w-44 rounded-full border border-white/10 bg-slateSurface py-1.5 pl-8 pr-3 text-xs text-ice placeholder:text-mutedMeta focus:border-accent/50 focus:outline-none"
                />
              </div>
              <button
                onClick={() => setReverseOrder((v) => !v)}
                className="flex h-8 w-8 items-center justify-center rounded-full border border-white/10 bg-slateSurface text-mutedMeta transition hover:text-ice"
                title="Reverse order"
              >
                <ArrowUpDown className="h-3.5 w-3.5" />
              </button>
            </div>
          </div>

          <div className="grid gap-3 md:grid-cols-2">
            {pagedEpisodes.map((ep, idx) => {
              const epNum = extractEpisodeNumber(ep, safePage * PAGE_SIZE + idx);
              const epTitle = extractEpisodeTitle(ep);
              const thumb = ep.thumbnailUrl || ep.backdropUrl || ep.posterUrl;
              const prog = ep.progress;
              const pct =
                prog && !prog.watched && prog.durationMs > 0 && prog.positionMs > 5000
                  ? Math.min(100, (prog.positionMs / prog.durationMs) * 100)
                  : 0;

              return (
                <div
                  key={ep.id}
                  onClick={() => {
                    if (ep.online) onPlay(ep, group.episodes);
                  }}
                  className={`group flex cursor-pointer items-center gap-3.5 rounded-mx border border-white/10 bg-slateSurface/70 p-2.5 transition ${
                    ep.online
                      ? "hover:border-accent/50 hover:bg-slateCard"
                      : "cursor-not-allowed opacity-55"
                  }`}
                >
                  <div className="relative h-20 w-36 shrink-0 overflow-hidden rounded-mxSm bg-obsidian">
                    {thumb ? (
                      <img
                        src={thumb}
                        alt={epTitle}
                        loading="lazy"
                        className={`h-full w-full object-cover transition duration-300 group-hover:scale-105 ${
                          ep.online ? "" : "muxy-offline-poster"
                        }`}
                      />
                    ) : (
                      <div className="flex h-full w-full items-center justify-center text-white/20">
                        <Film className="h-6 w-6" />
                      </div>
                    )}
                    <span className="absolute left-1.5 top-1.5 rounded bg-black/80 px-1.5 py-0.5 text-[10px] font-bold text-white">
                      EP {epNum ?? "?"}
                    </span>
                    {prog?.watched && (
                      <span className="absolute right-1.5 top-1.5 flex h-5 w-5 items-center justify-center rounded-full bg-online text-obsidian">
                        <Check className="h-3 w-3 stroke-[3]" />
                      </span>
                    )}
                    {pct > 0 && (
                      <div className="absolute inset-x-0 bottom-0 h-1 bg-black/60">
                        <div
                          className="h-full bg-accent"
                          style={{ width: `${pct}%` }}
                        />
                      </div>
                    )}
                  </div>

                  <div className="min-w-0 flex-1 space-y-1">
                    <div className="truncate text-sm font-semibold text-ice group-hover:text-accent">
                      {epTitle}
                    </div>
                    <div className="text-[11px] text-mutedMeta">
                      {ep.season != null ? `Season ${ep.season} · ` : ""}
                      {formatBytes(ep.sizeBytes)}
                      {prog && prog.durationMs > 0
                        ? ` · ${formatDuration(prog.durationMs)}`
                        : ""}
                      {" · "}
                      {ep.deviceName}
                    </div>
                  </div>

                  <div className="flex shrink-0 items-center gap-1 pr-1">
                    {!ep.isLocal && ep.online && (
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          onDownload(ep);
                        }}
                        title="Download episode"
                        className="flex h-8 w-8 items-center justify-center rounded-full border border-white/10 bg-obsidian/70 text-mutedMeta transition hover:border-accent/50 hover:text-accent"
                      >
                        <ArrowDownToLine className="h-3.5 w-3.5" />
                      </button>
                    )}
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        onShare(ep);
                      }}
                      title="Share episode"
                      className="flex h-8 w-8 items-center justify-center rounded-full border border-white/10 bg-obsidian/70 text-mutedMeta transition hover:border-accent/50 hover:text-accent"
                    >
                      <Share2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </section>
      ) : (
        /* Standalone Movie / Personal Metadata Card */
        <section className="grid gap-3 rounded-mx border border-white/10 bg-slateSurface/60 p-5 sm:grid-cols-2 lg:grid-cols-4 text-xs">
          <div>
            <div className="text-mutedMeta">Source Device</div>
            <div className="mt-0.5 font-semibold text-ice">{lead.deviceName}</div>
          </div>
          <div>
            <div className="text-mutedMeta">Format</div>
            <div className="mt-0.5 font-semibold text-ice">
              {(lead.container ?? "VIDEO").toUpperCase()}
            </div>
          </div>
          <div>
            <div className="text-mutedMeta">File Size</div>
            <div className="mt-0.5 font-semibold text-ice">
              {formatBytes(lead.sizeBytes)}
            </div>
          </div>
          <div className="min-w-0">
            <div className="text-mutedMeta">Path</div>
            <div className="mt-0.5 truncate font-mono text-[11px] text-ice/85">
              {lead.relativePath}
            </div>
          </div>
        </section>
      )}
    </div>
  );
}
