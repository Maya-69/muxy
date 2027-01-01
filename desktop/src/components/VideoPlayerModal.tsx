import { useEffect, useRef, useState } from "react";
import { ExternalLink, X } from "lucide-react";
import { formatDuration, muxyApi } from "../lib/api";
import type { PlaybackSource } from "../types/muxy";

interface Props {
  source: PlaybackSource;
  onClose: () => void;
  onProgressSaved: () => void;
}

export function VideoPlayerModal({ source, onClose, onProgressSaved }: Props) {
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const [playError, setPlayError] = useState<string | null>(null);
  const [activePlayerMsg, setActivePlayerMsg] = useState<string | null>(null);
  const lastSavedRef = useRef<number>(0);

  const subBase = source.streamUrl.split("/api/v1/stream/")[0];
  const tokenParam = source.streamUrl.includes("token=")
    ? source.streamUrl.split("token=")[1]
    : "";

  const persistProgress = async (force = false) => {
    const el = videoRef.current;
    if (!el || !Number.isFinite(el.duration) || el.duration <= 0) return;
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
      // Ignore transient save errors during rapid seek
    }
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        void persistProgress(true).finally(onClose);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      void persistProgress(true);
    };
  }, []);

  const handleLaunchExternal = async (player: string) => {
    try {
      const startMs = videoRef.current
        ? videoRef.current.currentTime * 1000
        : source.positionMs;
      await muxyApi.openExternalPlayer(
        player,
        source.streamUrl,
        startMs,
        source.title,
      );
      setActivePlayerMsg(`Launched in ${player} (lossless Direct Play).`);
      videoRef.current?.pause();
    } catch (err) {
      setPlayError(String(err));
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex flex-col bg-obsidian/98 backdrop-blur-md">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-white/10 px-6 py-3">
        <div className="min-w-0">
          <h2 className="truncate text-base font-semibold text-ice">
            {source.title}
          </h2>
          <p className="text-xs text-mutedMeta">
            {source.deviceName} · Direct Play (original quality)
            {source.positionMs > 5000 &&
              ` · Resuming from ${formatDuration(source.positionMs)}`}
          </p>
        </div>

        <div className="flex items-center gap-2">
          {source.availableExternalPlayers.map((p) => (
            <button
              key={p}
              onClick={() => handleLaunchExternal(p)}
              className="inline-flex items-center gap-1.5 rounded-full border border-white/15 bg-slateSurface px-3.5 py-1.5 text-xs font-medium text-ice hover:bg-white/10"
              title={`Recommended for MKV / HEVC / ASS anime subtitles`}
            >
              <ExternalLink className="h-3.5 w-3.5" />
              Open in {p}
            </button>
          ))}
          <button
            onClick={() => void persistProgress(true).finally(onClose)}
            className="inline-flex h-9 w-9 items-center justify-center rounded-full bg-white/10 text-ice hover:bg-white/20"
            aria-label="Close player"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      </div>

      <div className="relative flex flex-1 items-center justify-center overflow-hidden bg-black p-4">
        <video
          ref={videoRef}
          src={source.streamUrl}
          controls
          autoPlay
          crossOrigin="anonymous"
          className="max-h-full w-full max-w-6xl rounded-xl bg-black"
          onLoadedMetadata={() => {
            if (videoRef.current && source.positionMs > 5000) {
              videoRef.current.currentTime = source.positionMs / 1000;
            }
          }}
          onTimeUpdate={() => void persistProgress(false)}
          onPause={() => void persistProgress(true)}
          onEnded={() => void persistProgress(true)}
          onError={() =>
            setPlayError(
              "The built-in HTML5 player couldn't decode this container/codec (common for MKV/HEVC/ASS). Click Open in ffplay/mpv above for lossless Direct Play.",
            )
          }
        >
          {source.subtitles.map((sub, idx) => (
            <track
              key={sub.id}
              kind="subtitles"
              label={sub.label}
              src={`${subBase}/api/v1/subtitles/${source.itemId}/${sub.id}?token=${tokenParam}`}
              default={idx === 0}
            />
          ))}
        </video>

        {(playError || activePlayerMsg) && (
          <div className="absolute bottom-6 left-1/2 -translate-x-1/2 rounded-2xl border border-white/15 bg-obsidian/90 px-4 py-2.5 text-center text-xs text-ice shadow-xl">
            {playError ?? activePlayerMsg}
          </div>
        )}
      </div>
    </div>
  );
}
