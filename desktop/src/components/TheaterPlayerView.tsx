import { useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowDownToLine,
  ArrowLeft,
  ArrowUpDown,
  Camera,
  Check,
  Cpu,
  ExternalLink,
  FastForward,
  Film,
  Loader2,
  Maximize,
  Minimize,
  Pause,
  Play,
  Rewind,
  Search,
  Share2,
  SkipBack,
  SkipForward,
  SlidersHorizontal,
  Subtitles,
  Volume2,
  VolumeX,
} from "lucide-react";
import {
  extractEpisodeNumber,
  extractEpisodeTitle,
  formatDuration,
  muxyApi,
} from "../lib/api";
import type { CatalogEntry, MpvState, PlaybackSource } from "../types/muxy";

interface Props {
  entry: CatalogEntry;
  episodes: CatalogEntry[];
  mode: "html5" | "mpv";
  loading?: boolean;
  source: PlaybackSource | null;
  mpvInitial: MpvState | null;
  autoNextDefault?: boolean;
  onBack: () => void;
  onSelectEpisode: (ep: CatalogEntry) => void;
  onSwitchToMpv: (entry: CatalogEntry) => void;
  onDownload: (entry: CatalogEntry) => void;
  onShare: (entry: CatalogEntry) => void;
  onProgressSaved: () => void;
}

const SPEEDS = [0.5, 0.75, 1, 1.25, 1.5, 2];

export function TheaterPlayerView({
  entry,
  episodes,
  mode,
  loading = false,
  source,
  mpvInitial,
  autoNextDefault = true,
  onBack,
  onSelectEpisode,
  onSwitchToMpv,
  onDownload,
  onShare,
  onProgressSaved,
}: Props) {
  const stageRef = useRef<HTMLDivElement | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const lastSavedRef = useRef(0);
  const mpvSawRunningRef = useRef(false);

  const [isFullscreen, setIsFullscreen] = useState(false);
  const [showTracksPopover, setShowTracksPopover] = useState(false);
  const [hoverSec, setHoverSec] = useState<number | null>(null);
  const [playError, setPlayError] = useState<string | null>(null);
  const [autoplay, setAutoplay] = useState(true);
  const [autoNext, setAutoNext] = useState(autoNextDefault);
  const [epSearch, setEpSearch] = useState("");
  const [reverseEps, setReverseEps] = useState(false);

  // HTML5 playback state
  const [htmlPaused, setHtmlPaused] = useState(false);
  const [htmlPos, setHtmlPos] = useState((source?.positionMs ?? 0) / 1000);
  const [htmlDur, setHtmlDur] = useState((source?.durationMs ?? 0) / 1000);
  const [htmlVol, setHtmlVol] = useState(1);
  const [htmlMuted, setHtmlMuted] = useState(false);
  const [htmlSpeed, setHtmlSpeed] = useState(1);

  // mpv playback state
  const [mpv, setMpv] = useState<MpvState | null>(mpvInitial);
  const [mpvSeeking, setMpvSeeking] = useState<number | null>(null);

  useEffect(() => {
    setMpv(mpvInitial);
    mpvSawRunningRef.current = Boolean(mpvInitial?.running);
    setPlayError(null);
  }, [mpvInitial, entry.id]);

  const hasEpisodes = episodes.length > 1;
  const curIdx = episodes.findIndex((e) => e.id === entry.id);
  const prevEp = curIdx > 0 ? episodes[curIdx - 1] : null;
  const nextEp = curIdx >= 0 && curIdx < episodes.length - 1 ? episodes[curIdx + 1] : null;

  const filteredEpisodes = useMemo(() => {
    const q = epSearch.trim().toLowerCase();
    const list = episodes.filter((ep) => {
      if (!q) return true;
      const num = extractEpisodeNumber(ep);
      const t = extractEpisodeTitle(ep).toLowerCase();
      return t.includes(q) || (num != null && String(num).includes(q));
    });
    return reverseEps ? [...list].reverse() : list;
  }, [episodes, epSearch, reverseEps]);

  // Poll mpv status
  useEffect(() => {
    if (mode !== "mpv" || loading) return;
    const timer = window.setInterval(() => {
      muxyApi
        .mpvStatus()
        .then((next) => {
          setMpv(next);
          if (next.running) {
            mpvSawRunningRef.current = true;
          } else if (mpvSawRunningRef.current) {
            mpvSawRunningRef.current = false;
            onProgressSaved();
            if (autoNext && nextEp && nextEp.online && next.durationSec > 10 && next.positionSec >= next.durationSec * 0.92) {
              onSelectEpisode(nextEp);
            }
          }
        })
        .catch(() => {});
    }, 450);
    return () => window.clearInterval(timer);
  }, [mode, loading, autoNext, nextEp, onProgressSaved, onSelectEpisode]);

  useEffect(() => {
    const onFs = () => setIsFullscreen(Boolean(document.fullscreenElement));
    document.addEventListener("fullscreenchange", onFs);
    return () => document.removeEventListener("fullscreenchange", onFs);
  }, []);

  const persistHtmlProgress = async (force = false) => {
    const el = videoRef.current;
    if (!el || !source || !Number.isFinite(el.duration) || el.duration <= 0) return;
    const now = Date.now();
    if (!force && now - lastSavedRef.current < 4500) return;
    lastSavedRef.current = now;
    try {
      await muxyApi.saveWatchProgress(
        source.canonicalKey,
        el.currentTime * 1000,
        el.duration * 1000,
      );
      if (force) onProgressSaved();
    } catch {
      // Ignore transient save errors
    }
  };

  useEffect(() => {
    return () => {
      if (mode === "html5") void persistHtmlProgress(true);
    };
  }, [mode, source?.itemId]);

  const sendMpv = async (action: string, value?: unknown) => {
    try {
      const next = await muxyApi.mpvCommand(action, value);
      setMpv(next);
      if (action === "stop") {
        onProgressSaved();
        onBack();
      }
    } catch {
      // Ignore transient IPC errors
    }
  };

  const toggleFullscreen = async () => {
    if (mode === "mpv") {
      await sendMpv("fullscreen");
      return;
    }
    const el = stageRef.current;
    if (!el) return;
    try {
      if (document.fullscreenElement) await document.exitFullscreen();
      else await el.requestFullscreen();
    } catch {
      // Ignore
    }
  };

  const pos = mode === "mpv" ? (mpvSeeking ?? mpv?.positionSec ?? 0) : htmlPos;
  const dur = mode === "mpv" ? Math.max(mpv?.durationSec ?? 0, 0) : Math.max(htmlDur, 0);
  const paused = mode === "mpv" ? Boolean(mpv?.paused) : htmlPaused;
  const vol = mode === "mpv" ? (mpv?.volume ?? 100) / 100 : htmlVol;
  const muted = mode === "mpv" ? Boolean(mpv?.muted) : htmlMuted;
  const speed = mode === "mpv" ? (mpv?.speed ?? 1) : htmlSpeed;
  const chapters = mode === "mpv" ? (mpv?.chapters ?? []) : [];
  const pct = dur > 0 ? Math.min(100, Math.max(0, (pos / dur) * 100)) : 0;

  const hoverChapterLabel = useMemo(() => {
    if (hoverSec === null) return "";
    const ch = [...chapters].reverse().find((c) => hoverSec >= c.timeSec);
    return ch
      ? `${formatDuration(hoverSec * 1000)} · ${ch.title}`
      : formatDuration(hoverSec * 1000);
  }, [hoverSec, chapters]);

  const handleTogglePause = () => {
    if (mode === "mpv") {
      void sendMpv("toggle_pause");
      return;
    }
    const el = videoRef.current;
    if (!el) return;
    if (el.paused) void el.play();
    else el.pause();
  };

  const handleSeekRel = (delta: number) => {
    if (mode === "mpv") {
      void sendMpv("seek_rel", delta);
      return;
    }
    const el = videoRef.current;
    if (!el) return;
    el.currentTime = Math.max(0, Math.min(el.duration || 0, el.currentTime + delta));
  };

  const handleSeekAbs = (sec: number) => {
    const clamped = Math.max(0, Math.min(dur || sec, sec));
    if (mode === "mpv") {
      setMpvSeeking(null);
      void sendMpv("seek", clamped);
      return;
    }
    const el = videoRef.current;
    if (el) el.currentTime = clamped;
    setHtmlPos(clamped);
  };

  const handleVolume = (next: number) => {
    if (mode === "mpv") {
      void sendMpv("volume", Math.round(next * 150));
      return;
    }
    const el = videoRef.current;
    setHtmlVol(next);
    setHtmlMuted(next === 0);
    if (el) {
      el.volume = Math.min(1, next);
      el.muted = next === 0;
    }
  };

  const handleMuteToggle = () => {
    if (mode === "mpv") {
      void sendMpv("mute");
      return;
    }
    const el = videoRef.current;
    const next = !htmlMuted;
    setHtmlMuted(next);
    if (el) el.muted = next;
  };

  const handleCycleSpeed = () => {
    const curSpeedIdx = SPEEDS.findIndex((s) => Math.abs(s - speed) < 0.05);
    const next = SPEEDS[(curSpeedIdx + 1) % SPEEDS.length];
    if (mode === "mpv") {
      void sendMpv("speed", next);
      return;
    }
    setHtmlSpeed(next);
    if (videoRef.current) videoRef.current.playbackRate = next;
  };

  const handleBack = () => {
    if (mode === "html5") void persistHtmlProgress(true).finally(onBack);
    else void sendMpv("stop");
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement)?.tagName === "INPUT") return;
      if (e.key === "Escape" && !document.fullscreenElement) handleBack();
      else if (e.key === " ") {
        e.preventDefault();
        handleTogglePause();
      } else if (e.key === "ArrowLeft") handleSeekRel(-10);
      else if (e.key === "ArrowRight") handleSeekRel(10);
      else if (e.key.toLowerCase() === "f") void toggleFullscreen();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [mode, dur, htmlPaused, mpv?.paused]);

  const backdropArt = entry.backdropUrl || entry.posterUrl || entry.thumbnailUrl;
  const subBase = source?.streamUrl.split("/api/v1/stream/")[0] ?? "";
  const tokenParam = source?.streamUrl.includes("token=")
    ? source.streamUrl.split("token=")[1]
    : "";
  const currentEpNum = extractEpisodeNumber(entry, curIdx >= 0 ? curIdx : undefined);
  const currentEpTitle = extractEpisodeTitle(entry);

  const selectedAudio = mpv?.audioTracks.find((t) => t.selected)?.id ?? 1;
  const selectedSub = mpv?.subTracks.find((t) => t.selected)?.id ?? 0;

  return (
    <div ref={stageRef} className="space-y-4 muxy-enter">
      {/* Main Watch Grid: Player Left + Scrollable Episodes Right (100% width if standalone!) */}
      <div
        className={`grid gap-4 ${
          hasEpisodes && !isFullscreen ? "lg:grid-cols-[minmax(0,1fr)_340px]" : "grid-cols-1"
        }`}
      >
        {/* LEFT: Video Stage + Controls + Utility Bar (Reference #11) */}
        <div className="min-w-0 space-y-3">
          <div className="overflow-hidden rounded-mxLg border border-white/10 bg-black shadow-2xl">
            {/* Top Overlay Header */}
            <div className="flex items-center justify-between border-b border-white/5 bg-slateSurface/80 px-4 py-2.5">
              <div className="flex min-w-0 items-center gap-3">
                <button
                  onClick={handleBack}
                  className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full border border-white/15 bg-obsidian/70 text-ice transition hover:bg-ice hover:text-obsidian"
                  title="Back"
                >
                  <ArrowLeft className="h-4 w-4" />
                </button>
                <div className="min-w-0">
                  <div className="truncate text-sm font-bold text-ice">
                    {entry.title}
                  </div>
                  {hasEpisodes && (
                    <div className="truncate text-[11px] text-mutedMeta">
                      Episode {currentEpNum ?? "?"} · {currentEpTitle}
                    </div>
                  )}
                </div>
              </div>

              <div className="flex shrink-0 items-center gap-2 text-[11px]">
                <span className="rounded-full bg-obsidian/80 px-2.5 py-1 text-mutedMeta">
                  {entry.deviceName} ·{" "}
                  <span className="text-ice">
                    {mode === "mpv"
                      ? `mpv (${mpv?.hwdec && mpv.hwdec !== "no" ? "HW" : "SW"})`
                      : "Direct"}
                  </span>
                </span>
              </div>
            </div>

            {/* Video Stage */}
            <div className="relative aspect-video w-full bg-black">
              {loading ? (
                <div className="flex h-full w-full flex-col items-center justify-center gap-3 text-mutedMeta">
                  <Loader2 className="h-8 w-8 animate-spin text-accent" />
                  <span className="text-xs">Opening {entry.title}...</span>
                </div>
              ) : mode === "html5" && source ? (
                <video
                  ref={videoRef}
                  src={source.streamUrl}
                  autoPlay={autoplay}
                  crossOrigin="anonymous"
                  onClick={handleTogglePause}
                  className="h-full w-full cursor-pointer object-contain"
                  onLoadedMetadata={() => {
                    const el = videoRef.current;
                    if (!el) return;
                    if (Number.isFinite(el.duration)) setHtmlDur(el.duration);
                    if (source.positionMs > 5000) el.currentTime = source.positionMs / 1000;
                  }}
                  onTimeUpdate={() => {
                    const el = videoRef.current;
                    if (!el) return;
                    setHtmlPos(el.currentTime);
                    if (Number.isFinite(el.duration)) setHtmlDur(el.duration);
                    void persistHtmlProgress(false);
                  }}
                  onPlay={() => setHtmlPaused(false)}
                  onPause={() => {
                    setHtmlPaused(true);
                    void persistHtmlProgress(true);
                  }}
                  onEnded={() => {
                    setHtmlPaused(true);
                    void persistHtmlProgress(true);
                    if (autoNext && nextEp && nextEp.online) {
                      onSelectEpisode(nextEp);
                    }
                  }}
                  onError={() =>
                    setPlayError(
                      "HTML5 couldn't decode this codec. Switch to mpv for lossless MKV / HEVC / Opus / ASS Direct Play.",
                    )
                  }
                >
                  {source.subtitles.map((sub, i) => (
                    <track
                      key={sub.id}
                      kind="subtitles"
                      label={sub.label}
                      src={`${subBase}/api/v1/subtitles/${source.itemId}/${sub.id}?token=${tokenParam}`}
                      default={i === 0}
                    />
                  ))}
                </video>
              ) : (
                /* Clean Minimal mpv Companion Stage (Zero bloated text!) */
                <div className="relative flex h-full w-full flex-col items-center justify-center overflow-hidden px-6 text-center">
                  {backdropArt && (
                    <img
                      src={backdropArt}
                      alt={entry.title}
                      className="pointer-events-none absolute inset-0 h-full w-full object-cover opacity-40"
                    />
                  )}
                  <div className="absolute inset-0 bg-gradient-to-t from-black/90 via-black/45 to-black/50" />
                  <div className="relative z-10 flex flex-col items-center gap-3">
                    <button
                      onClick={handleTogglePause}
                      className="flex h-16 w-16 items-center justify-center rounded-full bg-ice/90 text-obsidian shadow-2xl transition hover:scale-105 hover:bg-accent hover:text-accentInk"
                    >
                      {paused ? (
                        <Play className="ml-0.5 h-7 w-7 fill-current" />
                      ) : (
                        <Pause className="h-7 w-7 fill-current" />
                      )}
                    </button>
                    <div className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-black/60 px-3.5 py-1 text-xs text-ice backdrop-blur-md">
                      <span
                        className={`h-2 w-2 rounded-full ${
                          mpv?.running ? "bg-online" : "bg-mutedMeta"
                        }`}
                      />
                      {mpv?.running ? "Streaming in mpv window" : "Playback ended"}
                    </div>
                  </div>
                </div>
              )}

              {playError && (
                <div className="absolute left-1/2 top-1/2 z-30 flex -translate-x-1/2 -translate-y-1/2 flex-col items-center gap-3 rounded-mx border border-red-400/30 bg-obsidian/95 px-6 py-4 text-center shadow-2xl">
                  <p className="max-w-sm text-xs text-red-200">{playError}</p>
                  <button
                    onClick={() => {
                      setPlayError(null);
                      onSwitchToMpv(entry);
                    }}
                    className="rounded-full bg-accent px-5 py-2 text-xs font-semibold text-accentInk"
                  >
                    Open in mpv
                  </button>
                </div>
              )}
            </div>

            {/* Track / Delay / Chapter Panel */}
            {showTracksPopover && mode === "mpv" && mpv && (
              <div className="grid gap-3 border-t border-white/10 bg-slateSurface px-4 py-3 sm:grid-cols-2 lg:grid-cols-4 muxy-enter">
                <label className="block space-y-1 text-[11px] text-mutedMeta">
                  <span>Audio Track</span>
                  <select
                    value={selectedAudio}
                    onChange={(e) => void sendMpv("audio_track", Number(e.target.value))}
                    className="w-full rounded-mxSm border border-white/10 bg-obsidian px-2.5 py-1.5 text-xs text-ice"
                  >
                    {mpv.audioTracks.length === 0 ? (
                      <option value={1}>Default</option>
                    ) : (
                      mpv.audioTracks.map((t) => (
                        <option key={t.id} value={t.id}>
                          {t.title}
                        </option>
                      ))
                    )}
                  </select>
                </label>

                <label className="block space-y-1 text-[11px] text-mutedMeta">
                  <span>Subtitles</span>
                  <select
                    value={selectedSub}
                    onChange={(e) => void sendMpv("sub_track", Number(e.target.value))}
                    className="w-full rounded-mxSm border border-white/10 bg-obsidian px-2.5 py-1.5 text-xs text-ice"
                  >
                    <option value={0}>Off</option>
                    {mpv.subTracks.map((t) => (
                      <option key={t.id} value={t.id}>
                        {t.title}
                        {t.external ? " [Ext]" : ""}
                      </option>
                    ))}
                  </select>
                </label>

                <div className="text-[11px] text-mutedMeta">
                  <span>Sub delay: {mpv.subDelay.toFixed(1)}s</span>
                  <div className="mt-1 flex gap-1.5">
                    <button
                      onClick={() => void sendMpv("sub_delay", Number((mpv.subDelay - 0.1).toFixed(2)))}
                      className="rounded-full bg-white/10 px-2.5 py-1 text-ice hover:bg-white/20"
                    >
                      −0.1s
                    </button>
                    <button
                      onClick={() => void sendMpv("sub_delay", 0)}
                      className="rounded-full bg-white/5 px-2 py-1 text-mutedMeta hover:text-ice"
                    >
                      0
                    </button>
                    <button
                      onClick={() => void sendMpv("sub_delay", Number((mpv.subDelay + 0.1).toFixed(2)))}
                      className="rounded-full bg-white/10 px-2.5 py-1 text-ice hover:bg-white/20"
                    >
                      +0.1s
                    </button>
                  </div>
                </div>

                <div className="flex items-end justify-end gap-2">
                  <button
                    onClick={() =>
                      void sendMpv(
                        "hwdec",
                        mpv.hwdec && mpv.hwdec !== "no" ? "no" : "auto-safe",
                      )
                    }
                    className="inline-flex items-center gap-1 rounded-full border border-white/15 px-3 py-1.5 text-[11px] text-ice hover:bg-white/10"
                  >
                    <Cpu className="h-3 w-3" />
                    {mpv.hwdec && mpv.hwdec !== "no" ? "HW" : "SW"}
                  </button>
                  <button
                    onClick={() => void sendMpv("screenshot")}
                    className="inline-flex items-center gap-1 rounded-full border border-white/15 px-3 py-1.5 text-[11px] text-ice hover:bg-white/10"
                  >
                    <Camera className="h-3 w-3" />
                    Shot
                  </button>
                </div>
              </div>
            )}

            {/* Seekbar + Primary Controls (Reference #11) */}
            <div className="border-t border-white/5 bg-slateSurface/95 px-4 pb-3 pt-2.5">
              <div
                className="relative mb-2 flex items-center"
                onMouseMove={(e) => {
                  if (dur <= 0) return;
                  const rect = e.currentTarget.getBoundingClientRect();
                  const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
                  setHoverSec(ratio * dur);
                }}
                onMouseLeave={() => setHoverSec(null)}
              >
                {hoverSec !== null && dur > 0 && (
                  <div
                    className="pointer-events-none absolute -top-9 -translate-x-1/2 whitespace-nowrap rounded-full bg-ice px-3 py-1 text-[11px] font-bold text-obsidian shadow-xl"
                    style={{
                      left: `${Math.max(8, Math.min(92, (hoverSec / dur) * 100))}%`,
                    }}
                  >
                    {hoverChapterLabel}
                  </div>
                )}
                <div className="pointer-events-none relative h-1 w-full overflow-hidden rounded-full bg-white/20">
                  <div
                    className="h-full rounded-full bg-accent transition-[width] duration-75"
                    style={{ width: `${pct}%` }}
                  />
                  {dur > 0 &&
                    chapters.slice(1).map((ch) => (
                      <span
                        key={ch.index}
                        className="absolute top-0 h-full w-[2px] bg-black/75"
                        style={{ left: `${(ch.timeSec / dur) * 100}%` }}
                      />
                    ))}
                </div>
                <input
                  type="range"
                  min={0}
                  max={dur > 0 ? dur : 1}
                  step={0.5}
                  value={Math.min(pos, dur > 0 ? dur : 1)}
                  onChange={(e) => {
                    const v = Number(e.target.value);
                    if (mode === "mpv") setMpvSeeking(v);
                    else setHtmlPos(v);
                  }}
                  onMouseUp={(e) => handleSeekAbs(Number((e.target as HTMLInputElement).value))}
                  onTouchEnd={(e) => handleSeekAbs(Number((e.target as HTMLInputElement).value))}
                  className="muxy-range-clean absolute inset-0 w-full"
                  aria-label="Seek timeline"
                />
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2 text-ice">
                <div className="flex items-center gap-2.5">
                  <button onClick={handleTogglePause} className="hover:text-accent">
                    {paused ? <Play className="h-5 w-5 fill-current" /> : <Pause className="h-5 w-5 fill-current" />}
                  </button>
                  {hasEpisodes && (
                    <button
                      disabled={!prevEp || !prevEp.online}
                      onClick={() => prevEp && onSelectEpisode(prevEp)}
                      className="opacity-85 hover:text-accent disabled:opacity-25"
                      title="Previous episode"
                    >
                      <SkipBack className="h-4 w-4 fill-current" />
                    </button>
                  )}
                  <button onClick={() => handleSeekRel(-10)} className="opacity-85 hover:text-accent">
                    <Rewind className="h-4 w-4 fill-current" />
                  </button>
                  <button onClick={() => handleSeekRel(10)} className="opacity-85 hover:text-accent">
                    <FastForward className="h-4 w-4 fill-current" />
                  </button>
                  {hasEpisodes && (
                    <button
                      disabled={!nextEp || !nextEp.online}
                      onClick={() => nextEp && onSelectEpisode(nextEp)}
                      className="opacity-85 hover:text-accent disabled:opacity-25"
                      title="Next episode"
                    >
                      <SkipForward className="h-4 w-4 fill-current" />
                    </button>
                  )}
                  <span className="ml-1 font-mono text-xs text-ice/85">
                    {formatDuration(pos * 1000)} / {dur > 0 ? formatDuration(dur * 1000) : "—"}
                  </span>
                </div>

                <div className="flex items-center gap-2.5">
                  <button onClick={handleMuteToggle} className="opacity-85 hover:opacity-100">
                    {muted || vol === 0 ? (
                      <VolumeX className="h-4 w-4 text-red-300" />
                    ) : (
                      <Volume2 className="h-4 w-4" />
                    )}
                  </button>
                  <input
                    type="range"
                    min={0}
                    max={1}
                    step={0.02}
                    value={muted ? 0 : Math.min(1, vol)}
                    onChange={(e) => handleVolume(Number(e.target.value))}
                    className="muxy-range-clean hidden w-20 sm:block"
                    aria-label="Volume"
                  />
                  <button
                    onClick={handleCycleSpeed}
                    className="rounded-full px-2 py-0.5 text-xs font-semibold hover:bg-white/10"
                  >
                    {speed}×
                  </button>
                  {mode === "mpv" && (
                    <button
                      onClick={() => setShowTracksPopover((v) => !v)}
                      className={`inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-xs font-semibold transition ${
                        showTracksPopover ? "bg-ice text-obsidian" : "hover:bg-white/10"
                      }`}
                    >
                      <Subtitles className="h-4 w-4" />
                      CC
                      <SlidersHorizontal className="h-3 w-3 opacity-70" />
                    </button>
                  )}
                  <button onClick={() => void toggleFullscreen()} className="hover:text-accent">
                    {isFullscreen ? <Minimize className="h-4 w-4" /> : <Maximize className="h-4 w-4" />}
                  </button>
                </div>
              </div>
            </div>
          </div>

          {/* Slim Utility Row below player (Reference #11: Autoplay, Auto Next, Prev/Next, Share, Download) */}
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-mx border border-white/10 bg-slateSurface/70 px-4 py-2.5 text-xs">
            <div className="flex flex-wrap items-center gap-3">
              <button
                onClick={() => setAutoplay((v) => !v)}
                className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 transition ${
                  autoplay ? "bg-accent/15 text-accent" : "text-mutedMeta hover:text-ice"
                }`}
              >
                <span className={`h-1.5 w-1.5 rounded-full ${autoplay ? "bg-accent" : "bg-mutedMeta"}`} />
                Autoplay
              </button>
              {hasEpisodes && (
                <button
                  onClick={() => setAutoNext((v) => !v)}
                  className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 transition ${
                    autoNext ? "bg-accent/15 text-accent" : "text-mutedMeta hover:text-ice"
                  }`}
                >
                  <span className={`h-1.5 w-1.5 rounded-full ${autoNext ? "bg-accent" : "bg-mutedMeta"}`} />
                  Auto Next
                </button>
              )}
              {mode === "html5" && (
                <button
                  onClick={() => onSwitchToMpv(entry)}
                  className="inline-flex items-center gap-1 rounded-full border border-white/10 px-2.5 py-1 text-mutedMeta hover:text-ice"
                >
                  <ExternalLink className="h-3 w-3" />
                  Open in mpv
                </button>
              )}
            </div>

            <div className="flex flex-wrap items-center gap-2">
              {hasEpisodes && (
                <div className="flex items-center gap-2 pr-2 text-mutedMeta">
                  <button
                    disabled={!prevEp || !prevEp.online}
                    onClick={() => prevEp && onSelectEpisode(prevEp)}
                    className="hover:text-ice disabled:opacity-30"
                  >
                    Prev
                  </button>
                  <span className="font-semibold text-ice">
                    Ep {currentEpNum ?? "?"}
                  </span>
                  <button
                    disabled={!nextEp || !nextEp.online}
                    onClick={() => nextEp && onSelectEpisode(nextEp)}
                    className="hover:text-ice disabled:opacity-30"
                  >
                    Next
                  </button>
                </div>
              )}

              <button
                onClick={() => onShare(entry)}
                className="inline-flex items-center gap-1.5 rounded-full border border-white/10 bg-obsidian/60 px-3 py-1 text-ice hover:border-accent/50 hover:text-accent"
              >
                <Share2 className="h-3.5 w-3.5" />
                Share
              </button>
              {!entry.isLocal && entry.online && (
                <button
                  onClick={() => onDownload(entry)}
                  className="inline-flex items-center gap-1.5 rounded-full border border-white/10 bg-obsidian/60 px-3 py-1 text-ice hover:border-accent/50 hover:text-accent"
                >
                  <ArrowDownToLine className="h-3.5 w-3.5" />
                  Download
                </button>
              )}
            </div>
          </div>
        </div>

        {/* RIGHT: Scrollable Episodes Panel (ONLY shown when multiple episodes exist! Ref #11) */}
        {hasEpisodes && !isFullscreen && (
          <aside className="flex max-h-[calc(100vh-140px)] flex-col overflow-hidden rounded-mxLg border border-white/10 bg-slateSurface/75">
            <div className="flex items-center justify-between gap-2 border-b border-white/10 px-3.5 py-3">
              <span className="text-xs font-bold text-ice">
                Episodes ({episodes.length})
              </span>
              <div className="flex items-center gap-1.5">
                <div className="relative">
                  <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3 w-3 -translate-y-1/2 text-mutedMeta" />
                  <input
                    value={epSearch}
                    onChange={(e) => setEpSearch(e.target.value)}
                    placeholder="Find..."
                    className="w-28 rounded-full border border-white/10 bg-obsidian py-1 pl-7 pr-2 text-[11px] text-ice placeholder:text-mutedMeta focus:outline-none"
                  />
                </div>
                <button
                  onClick={() => setReverseEps((v) => !v)}
                  className="flex h-7 w-7 items-center justify-center rounded-full border border-white/10 bg-obsidian text-mutedMeta hover:text-ice"
                  title="Reverse order"
                >
                  <ArrowUpDown className="h-3 w-3" />
                </button>
              </div>
            </div>

            <div className="flex-1 space-y-1.5 overflow-y-auto p-2.5">
              {filteredEpisodes.map((ep, idx) => {
                const isCur = ep.id === entry.id;
                const epNum = extractEpisodeNumber(ep, idx);
                const epTitle = extractEpisodeTitle(ep);
                const thumb = ep.thumbnailUrl || ep.backdropUrl || ep.posterUrl;
                return (
                  <button
                    key={ep.id}
                    disabled={!ep.online}
                    onClick={() => onSelectEpisode(ep)}
                    className={`flex w-full items-center gap-2.5 rounded-mxSm border p-2 text-left transition ${
                      isCur
                        ? "border-accent/60 bg-slateCard shadow"
                        : ep.online
                          ? "border-transparent bg-obsidian/40 hover:border-white/15 hover:bg-slateCard/70"
                          : "cursor-not-allowed border-transparent opacity-45"
                    }`}
                  >
                    <div className="relative h-14 w-24 shrink-0 overflow-hidden rounded-lg bg-black">
                      {thumb ? (
                        <img
                          src={thumb}
                          alt={epTitle}
                          loading="lazy"
                          className="h-full w-full object-cover"
                        />
                      ) : (
                        <div className="flex h-full w-full items-center justify-center text-white/20">
                          <Film className="h-4 w-4" />
                        </div>
                      )}
                      <span className="absolute left-1 top-1 rounded bg-black/80 px-1.5 py-0.5 text-[9px] font-bold text-white">
                        EP {epNum ?? "?"}
                      </span>
                      {isCur && (
                        <div className="absolute inset-0 flex items-center justify-center bg-black/45">
                          <Play className="h-4 w-4 fill-white text-white" />
                        </div>
                      )}
                      {ep.progress?.watched && !isCur && (
                        <span className="absolute right-1 top-1 flex h-4 w-4 items-center justify-center rounded-full bg-online text-obsidian">
                          <Check className="h-2.5 w-2.5 stroke-[3]" />
                        </span>
                      )}
                    </div>
                    <div className="min-w-0 flex-1">
                      <div
                        className={`truncate text-xs font-semibold ${
                          isCur ? "text-accent" : "text-ice"
                        }`}
                      >
                        {epTitle}
                      </div>
                      <div className="mt-0.5 truncate text-[10px] text-mutedMeta">
                        {ep.season != null ? `S${ep.season} · ` : ""}
                        {ep.deviceName}
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          </aside>
        )}
      </div>
    </div>
  );
}
