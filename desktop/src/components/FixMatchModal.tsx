import { useState } from "react";
import { Loader2, Search, Star, X } from "lucide-react";
import { muxyApi } from "../lib/api";
import type { CatalogEntry, FolderCategory, MetadataCandidate } from "../types/muxy";

interface FixMatchModalProps {
  entry: CatalogEntry;
  onClose: () => void;
  onApplied: () => void;
}

export function FixMatchModal({ entry, onClose, onApplied }: FixMatchModalProps) {
  const [query, setQuery] = useState(entry.title);
  const [category, setCategory] = useState<FolderCategory>(
    entry.category === "personal" ? "movies" : entry.category,
  );
  const [year, setYear] = useState(entry.year ? String(entry.year) : "");
  const [results, setResults] = useState<MetadataCandidate[]>([]);
  const [loading, setLoading] = useState(false);
  const [applyingId, setApplyingId] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  const handleSearch = async () => {
    const trimmed = query.trim();
    if (!trimmed) return;
    setLoading(true);
    setError(null);
    try {
      const parsedYear = year.trim() ? Number(year.trim()) : undefined;
      const list = await muxyApi.searchMetadataMatches(
        trimmed,
        category,
        Number.isFinite(parsedYear) ? parsedYear : undefined,
      );
      setResults(list);
      if (list.length === 0) {
        setError("No matches found. Try a shorter title or switch Movies / Series / Anime.");
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const handleApply = async (cand: MetadataCandidate) => {
    setApplyingId(cand.externalId);
    setError(null);
    try {
      await muxyApi.applyMetadataMatch(entry.id, cand, entry.season, entry.episode);
      onApplied();
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setApplyingId(null);
    }
  };

  const handleClear = async () => {
    setLoading(true);
    setError(null);
    try {
      await muxyApi.clearMetadataMatch(entry.id);
      onApplied();
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm">
      <div className="flex max-h-[85vh] w-full max-w-2xl flex-col overflow-hidden rounded-3xl border border-white/10 bg-slateCard shadow-2xl">
        <div className="flex items-center justify-between border-b border-white/10 px-6 py-4">
          <div className="min-w-0">
            <h2 className="text-base font-bold text-ice">Fix Match</h2>
            <p className="truncate text-xs text-mutedMeta">{entry.relativePath}</p>
          </div>
          <button
            onClick={onClose}
            className="rounded-full p-2 text-mutedMeta hover:bg-white/10 hover:text-ice"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-3 border-b border-white/10 px-6 py-4">
          <div className="flex flex-wrap gap-2">
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") void handleSearch();
              }}
              placeholder="Search title..."
              className="min-w-[180px] flex-1 rounded-full border border-white/10 bg-obsidian px-4 py-2 text-sm text-ice placeholder:text-mutedMeta focus:outline-none"
            />
            <select
              value={category}
              onChange={(e) => setCategory(e.target.value as FolderCategory)}
              className="rounded-full border border-white/10 bg-obsidian px-3 py-2 text-sm text-ice focus:outline-none"
            >
              <option value="anime">Anime (AniList)</option>
              <option value="movies">Movie (TMDB)</option>
              <option value="series">Series (TMDB)</option>
            </select>
            <input
              value={year}
              onChange={(e) => setYear(e.target.value.replace(/\D/g, "").slice(0, 4))}
              placeholder="Year"
              className="w-20 rounded-full border border-white/10 bg-obsidian px-3 py-2 text-sm text-ice placeholder:text-mutedMeta focus:outline-none"
            />
            <button
              onClick={() => void handleSearch()}
              disabled={loading}
              className="inline-flex items-center gap-1.5 rounded-full bg-ice px-4 py-2 text-sm font-semibold text-obsidian hover:bg-white disabled:opacity-50"
            >
              {loading ? <Loader2 className="h-4 w-4 animate-spin" /> : <Search className="h-4 w-4" />}
              Search
            </button>
          </div>
          <div className="flex items-center justify-between text-[11px] text-mutedMeta">
            <span>AniList works with no API key. Movies & Series use your local TMDB key in Settings.</span>
            {entry.metadataLocked && (
              <button
                onClick={() => void handleClear()}
                className="text-red-300 hover:underline"
              >
                Reset Match
              </button>
            )}
          </div>
          {error && (
            <div className="rounded-xl border border-red-400/30 bg-red-950/40 px-3 py-2 text-xs text-red-200">
              {error}
            </div>
          )}
        </div>

        <div className="flex-1 space-y-2 overflow-y-auto px-6 py-4">
          {results.length === 0 ? (
            <div className="py-8 text-center text-xs text-mutedMeta">
              Click <strong>Search</strong> to look up artwork and metadata candidates.
            </div>
          ) : (
            results.map((cand) => (
              <div
                key={`${cand.source}-${cand.externalId}`}
                className="flex gap-3 rounded-2xl border border-white/10 bg-obsidian/50 p-3"
              >
                <div className="h-24 w-16 shrink-0 overflow-hidden rounded-xl bg-slateSurface">
                  {cand.posterUrl ? (
                    <img
                      src={cand.posterUrl}
                      alt={cand.title}
                      className="h-full w-full object-cover"
                    />
                  ) : null}
                </div>
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="truncate text-sm font-semibold text-ice">{cand.title}</span>
                    {cand.year && (
                      <span className="rounded-full bg-white/10 px-2 py-0.5 text-[10px] text-mutedMeta">
                        {cand.year}
                      </span>
                    )}
                    {cand.rating && (
                      <span className="inline-flex items-center gap-1 rounded-full bg-amber-500/15 px-2 py-0.5 text-[10px] font-medium text-amber-300">
                        <Star className="h-2.5 w-2.5 fill-current" />
                        {cand.rating.toFixed(1)}
                      </span>
                    )}
                    <span className="rounded-full bg-white/5 px-2 py-0.5 text-[10px] uppercase text-mutedMeta">
                      {cand.source}
                    </span>
                  </div>
                  {cand.genres.length > 0 && (
                    <div className="mt-1 text-[11px] text-mutedMeta">
                      {cand.genres.slice(0, 4).join(" · ")}
                    </div>
                  )}
                  {cand.overview && (
                    <p className="mt-1 line-clamp-2 text-xs text-mutedMeta/90">{cand.overview}</p>
                  )}
                </div>
                <div className="flex shrink-0 items-center">
                  <button
                    onClick={() => void handleApply(cand)}
                    disabled={applyingId !== null}
                    className="rounded-full bg-ice px-3.5 py-1.5 text-xs font-semibold text-obsidian hover:bg-white disabled:opacity-50"
                  >
                    {applyingId === cand.externalId ? "Saving..." : "Use Match"}
                  </button>
                </div>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
