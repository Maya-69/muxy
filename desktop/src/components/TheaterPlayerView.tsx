import { useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowLeft,
  Camera,
  Cpu,
  ExternalLink,
  FastForward,
  Maximize,
  Minimize,
  Pause,
  Play,
  Rewind,
  SlidersHorizontal,
  Subtitles,
  Volume2,
  VolumeX,
} from "lucide-react";
import { formatDuration, muxyApi } from "../lib/api";
import type { CatalogEntry, MpvState, PlaybackSource } from "../types/muxy";

interface Props {
  entry: CatalogEntry;
  mode: "html5" | "mpv";
  source: PlaybackSource | null;
  mpvInitial: MpvState | null;
  onBack: () => void;
  onSwitchToMpv: (entry: CatalogEntry) => void;
  onProgressSaved: () => void;
}

const SPEEDS = [0.5, 0.75, 1, 1.25, 1.5, 2];

export function TheaterPlayerView({
  entry,
  mode,
  source,
  mpvInitial,
  onBack,
  onSwitchToMpv,
  onProgressSaved,
}: Props) {
  const stageRef = useRef<HTMLDivElement | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const ambilightRef = useRef<HTMLCanvasElement | null>(null);
  const lastSavedRef = useRef(0);

  const [isFullscreen, setIsFullscreen] = useState(false);
  const [showTracksPopover, setShowTracksPopover] = useState(false);
  const [hoverSec, setHoverSec] = useState<number | null>(null);
  const [playError, setPlayError] = useState<string | null>(null);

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
  }, [mpvInitial]);

  // Poll mpv status (do NOT kill standalone mpv on tab switch — user controls it freely!)
  useEffect(() => {
    if (mode !== "mpv") return;
    const timer = window.setInterval(() => {
      muxyApi
        .mpvStatus()
        .then((next) => {
          setMpv(next);
          if (!next.running) {
            onProgressSaved();
          }
        })
        .catch(() => {});
    }, 450);
    return () => window.clearInterval(timer);
  }, [mode, onProgressSaved]);

  // Real-time 15fps Ambilight color spill sampler for HTML5 playback
  useEffect(() => {
    if (mode !== "html5") return;
    let raf = 0;
    let lastDraw = 0;
    const loop = (ts: number) => {
      raf = requestAnimationFrame(loop);
      if (ts - lastDraw < 65) return;
      lastDraw = ts;
      const vid = videoRef.current;
      const canvas = ambilightRef.current;
      if (!vid || !canvas || vid.readyState < 2 || vid.paused) return;
      const ctx = canvas.getContext("2d", { alpha: false });
      if (!ctx) return;
      try {
        ctx.drawImage(vid, 0, 0, canvas.width, canvas.height);
      } catch {
        // Fallback artwork glow stays visible
      }
    };
    raf = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(raf);
  }, [mode]);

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
  }, [mode]);

  const sendMpv = async (action: string, value?: unknown) => {
    try {
      const next = await muxyApi.mpvCommand(action, value);
      setMpv(next);
      if (action === "stop") {
        onProgressSaved();
        onBack();
      }
    } catch {
      // Ignore transient IPC error while closing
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
      // Ignore if rejected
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
    const curIdx = SPEEDS.findIndex((s) => Math.abs(s - speed) < 0.05);
    const next = SPEEDS[(curIdx + 1) % SPEEDS.length];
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

  const selectedAudio = mpv?.audioTracks.find((t) => t.selected)?.id ?? 1;
  const selectedSub = mpv?.subTracks.find((t) => t.selected)?.id ?? 0;

  return (
    <div
      ref={stageRef}
      className={`relative flex flex-col items-center justify-center overflow-hidden muxy-enter ${
        isFullscreen
          ? "fixed inset-0 z-50 bg-black p-0"
          : "min-h-[calc(100vh-118px)] rounded-mxLg px-4 py-5 md:px-10 md:py-7"
      }`}
    >
      {/* Ambient Color Spill Halo (Ref #2) */}
      {!isFullscreen && (
        <>
          <div
            className="muxy-player-ambient-backdrop muxy-ambient-breathe"
            style={{
              background: backdropArt
                ? `url("${backdropArt}") center / cover no-repeat`
                : "radial-gradient(circle at 22% 50%, rgb(var(--mx-glow-a)), transparent 55%), radial-gradient(circle at 78% 50%, rgb(var(--mx-glow-b)), transparent 55%)",
            }}
          />
          {mode === "html5" && (
            <canvas
              ref={ambilightRef}
              width={64}
              height={36}
              className="muxy-player-ambient-backdrop"
              style={{ width: "100%", height: "100%" }}
            />
          )}
          <div className="pointer-events-none absolute inset-0 bg-obsidian/35" />
        </>
      )}

      {/* Top Breadcrumb Bar (above theater frame) */}
      {!isFullscreen && (
        <div className="relative z-20 mb-3 flex w-full max-w-5xl items-center justify-between gap-2">
          <button
            onClick={handleBack}
            className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-obsidian/65 px-4 py-1.5 text-xs font-medium text-ice backdrop-blur-md transition hover:bg-ice hover:text-obsidian"
          >
            <ArrowLeft className="h-3.5 w-3.5" />
            Back to Library
          </button>
          <div className="flex items-center gap-2">
            <span className="rounded-full border border-white/10 bg-obsidian/65 px-3 py-1 text-[11px] text-mutedMeta backdrop-blur-md">
              {entry.deviceName} ·{" "}
              <span className="text-ice">
                {mode === "mpv"
                  ? `mpv Window · ${mpv?.hwdec && mpv.hwdec !== "no" ? "HW" : "SW"}`
                  : "Inline Ambilight"}
              </span>
            </span>
            {mode === "html5" && (
              <button
                onClick={() => onSwitchToMpv(entry)}
                className="inline-flex items-center gap-1.5 rounded-full border border-white/15 bg-obsidian/65 px-3 py-1 text-[11px] font-medium text-ice backdrop-blur-md hover:border-accent/60 hover:text-accent"
              >
                <ExternalLink className="h-3 w-3" />
                Open in mpv
              </button>
            )}
          </div>
        </div>
      )}

      {/* Unified Rounded Theater Frame (Top bar + Video slot + Bottom controls — ZERO HWND overlap!) */}
      <div
        className={`relative z-10 flex w-full max-w-5xl flex-col overflow-hidden bg-obsidian/92 shadow-[0_32px_90px_-15px_rgba(0,0,0,0.88)] ring-1 ring-white/15 backdrop-blur-md ${
          isFullscreen ? "h-full max-w-none rounded-none ring-0" : "rounded-mxLg"
        }`}
      >
        {/* Inner Title Row */}
        <div className="flex items-center justify-between border-b border-white/5 bg-black/55 px-5 py-2.5">
          <div className="truncate pr-4 text-sm font-semibold text-white">
            {entry.title}
          </div>
          <div className="flex shrink-0 items-center gap-2 text-[11px] font-semibold tracking-wide text-white/80">
            <span>{(entry.container || "VIDEO").toUpperCase()}</span>
            <span className="opacity-40">/</span>
            <span>
              {(mode === "mpv"
                ? (mpv?.subTracks.length ?? 0) > 0
                : (source?.subtitles.length ?? 0) > 0)
                ? "CC"
                : "DIRECT"}
            </span>
          </div>
        </div>

        {/* Video Stage (HTML5 inline w/ Ambilight OR Ambient mpv Now-Playing Hub) */}
        <div
          className={`relative w-full bg-black ${
            isFullscreen ? "flex-1" : "aspect-video"
          }`}
        >
          {mode === "html5" && source ? (
            <video
              ref={videoRef}
              src={source.streamUrl}
              autoPlay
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
            /* Clean Ambient Now-Playing Card for standalone mpv (full OSC controls live right on the mpv video window!) */
            <div className="relative flex h-full w-full flex-col items-center justify-center overflow-hidden px-6 text-center">
              {backdropArt && (
                <img
                  src={backdropArt}
                  alt={entry.title}
                  className="pointer-events-none absolute inset-0 h-full w-full scale-105 object-cover opacity-55 blur-sm"
                />
              )}
              <div className="absolute inset-0 bg-gradient-to-t from-black/85 via-black/45 to-black/65" />
              <div className="relative z-10 max-w-lg space-y-3">
                <div className="mx-auto inline-flex items-center gap-2 rounded-full border border-white/15 bg-black/55 px-3.5 py-1 text-[11px] font-medium text-accent backdrop-blur-md">
                  <span
                    className={`h-2 w-2 rounded-full ${
                      mpv?.running ? "bg-online" : "bg-mutedMeta"
                    }`}
                  />
                  {mpv?.running
                    ? `Playing in mpv · ${mpv.hwdec && mpv.hwdec !== "no" ? `HW (${mpv.hwdec})` : "SW"}`
                    : "mpv playback ended"}
                </div>
                <h2 className="text-2xl font-bold text-white drop-shadow">
                  {entry.title}
                </h2>
                <p className="text-xs leading-relaxed text-white/75">
                  The native <strong>mpv</strong> window has full on-screen controls
                  for audio tracks, subtitles, chapters, and volume — or use the
                  synced controls below.
                </p>
                <div className="flex flex-wrap justify-center gap-2 pt-1 text-[11px] text-white/70">
                  <span className="rounded-full bg-black/55 px-2.5 py-1 backdrop-blur-md">
                    <strong className="text-white">Space</strong> Pause
                  </span>
                  <span className="rounded-full bg-black/55 px-2.5 py-1 backdrop-blur-md">
                    <strong className="text-white">F</strong> Fullscreen
                  </span>
                  <span className="rounded-full bg-black/55 px-2.5 py-1 backdrop-blur-md">
                    <strong className="text-white">J</strong> Subs
                  </span>
                  <span className="rounded-full bg-black/55 px-2.5 py-1 backdrop-blur-md">
                    <strong className="text-white">#</strong> Audio
                  </span>
                  <span className="rounded-full bg-black/55 px-2.5 py-1 backdrop-blur-md">
                    <strong className="text-white">Z / X</strong> Sub Delay
                  </span>
                </div>
                {mpv?.running && (
                  <div className="flex justify-center gap-2 pt-2">
                    <button
                      onClick={() => void sendMpv("fullscreen")}
                      className="rounded-full bg-ice px-4 py-1.5 text-xs font-semibold text-obsidian transition hover:bg-accent hover:text-accentInk"
                    >
                      Toggle Fullscreen
                    </button>
                    <button
                      onClick={() => void sendMpv("screenshot")}
                      className="inline-flex items-center gap-1.5 rounded-full border border-white/20 bg-black/55 px-4 py-1.5 text-xs text-white backdrop-blur-md hover:bg-white/15"
                    >
                      <Camera className="h-3.5 w-3.5" />
                      Screenshot
                    </button>
                  </div>
                )}
              </div>
            </div>
          )}

          {playError && (
            <div className="absolute left-1/2 top-1/2 z-30 flex -translate-x-1/2 -translate-y-1/2 flex-col items-center gap-3 rounded-mx border border-red-400/30 bg-obsidian/92 px-6 py-4 text-center shadow-2xl">
              <p className="max-w-sm text-xs text-red-200">{playError}</p>
              <button
                onClick={() => {
                  setPlayError(null);
                  onSwitchToMpv(entry);
                }}
                className="rounded-full bg-accent px-5 py-2 text-xs font-semibold text-accentInk hover:opacity-90"
              >
                Open in mpv
              </button>
            </div>
          )}
        </div>

        {/* Track / Delay / Chapter Panel (renders cleanly below video slot, NEVER covered by HWND!) */}
        {showTracksPopover && mode === "mpv" && mpv && (
          <div className="grid gap-3 border-t border-white/10 bg-obsidian/95 px-5 py-3.5 sm:grid-cols-2 lg:grid-cols-4 muxy-enter">
            <label className="block space-y-1 text-[11px] text-mutedMeta">
              <span>Audio Track</span>
              <select
                value={selectedAudio}
                onChange={(e) => void sendMpv("audio_track", Number(e.target.value))}
                className="w-full rounded-mxSm border border-white/10 bg-slateCard px-2.5 py-1.5 text-xs text-ice focus:outline-none"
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
                className="w-full rounded-mxSm border border-white/10 bg-slateCard px-2.5 py-1.5 text-xs text-ice focus:outline-none"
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

            <div className="flex flex-col justify-between text-[11px] text-mutedMeta">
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
              <button
                onClick={() => setShowTracksPopover(false)}
                className="rounded-full bg-ice px-3 py-1.5 text-[11px] font-semibold text-obsidian"
              >
                Done
              </button>
            </div>

            {chapters.length > 0 && (
              <label className="block space-y-1 text-[11px] text-mutedMeta sm:col-span-2 lg:col-span-4">
                <span>Chapters ({chapters.length})</span>
                <div className="flex flex-wrap gap-1.5">
                  {chapters.map((c) => (
                    <button
                      key={c.index}
                      onClick={() => {
                        void sendMpv("seek", c.timeSec);
                        setShowTracksPopover(false);
                      }}
                      className="rounded-full border border-white/10 bg-slateCard px-3 py-1 text-[11px] text-ice hover:border-accent/60"
                    >
                      {formatDuration(c.timeSec * 1000)} · {c.title}
                    </button>
                  ))}
                </div>
              </label>
            )}
          </div>
        )}

        {/* Bottom Control Bar (Ref #2: Chapter-segmented seekbar + floating white pill!) */}
        <div className="border-t border-white/5 bg-black/80 px-5 pb-3.5 pt-3">
          <div
            className="relative mb-2.5 flex items-center"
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
                className="pointer-events-none absolute -top-9 -translate-x-1/2 whitespace-nowrap rounded-full bg-white px-3 py-1 text-[11px] font-bold text-slate-900 shadow-xl"
                style={{
                  left: `${Math.max(8, Math.min(92, (hoverSec / dur) * 100))}%`,
                }}
              >
                {hoverChapterLabel}
              </div>
            )}

            <div className="pointer-events-none relative h-1 w-full overflow-hidden rounded-full bg-white/25">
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

          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-3 text-white">
              <button
                onClick={handleTogglePause}
                className="transition hover:scale-110 hover:text-accent"
                title={paused ? "Play (Space)" : "Pause (Space)"}
              >
                {paused ? (
                  <Play className="h-5 w-5 fill-current" />
                ) : (
                  <Pause className="h-5 w-5 fill-current" />
                )}
              </button>
              <button
                onClick={() => handleSeekRel(-10)}
                className="opacity-85 transition hover:opacity-100 hover:text-accent"
                title="Back 10s"
              >
                <Rewind className="h-4 w-4 fill-current" />
              </button>
              <button
                onClick={() => handleSeekRel(10)}
                className="opacity-85 transition hover:opacity-100 hover:text-accent"
                title="Forward 10s"
              >
                <FastForward className="h-4 w-4 fill-current" />
              </button>
              <span className="ml-1 font-mono text-xs text-white/90">
                {formatDuration(pos * 1000)} / {dur > 0 ? formatDuration(dur * 1000) : "—"}
              </span>
            </div>

            <div className="flex items-center gap-3 text-white">
              <button
                onClick={handleMuteToggle}
                className="opacity-85 transition hover:opacity-100"
                title="Mute / Unmute"
              >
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
                style={{
                  background: `linear-gradient(to right, white ${
                    (muted ? 0 : Math.min(1, vol)) * 100
                  }%, rgba(255,255,255,0.28) 0%)`,
                  height: "3px",
                  borderRadius: "999px",
                }}
                aria-label="Volume"
              />
              <button
                onClick={handleCycleSpeed}
                className="rounded-full px-2 py-0.5 text-xs font-semibold opacity-90 transition hover:bg-white/15 hover:opacity-100"
                title="Cycle playback speed"
              >
                {speed}×
              </button>
              {mode === "mpv" && (
                <button
                  onClick={() => setShowTracksPopover((v) => !v)}
                  className={`inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-xs font-semibold transition ${
                    showTracksPopover
                      ? "bg-white text-slate-900"
                      : "opacity-90 hover:bg-white/15"
                  }`}
                  title="Audio, subtitles, delay & chapters"
                >
                  <Subtitles className="h-4 w-4" />
                  CC
                  <SlidersHorizontal className="h-3 w-3 opacity-70" />
                </button>
              )}
              <button
                onClick={() => void toggleFullscreen()}
                className="opacity-85 transition hover:opacity-100 hover:text-accent"
                title="Fullscreen (F)"
              >
                {isFullscreen ? (
                  <Minimize className="h-4 w-4" />
                ) : (
                  <Maximize className="h-4 w-4" />
                )}
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
