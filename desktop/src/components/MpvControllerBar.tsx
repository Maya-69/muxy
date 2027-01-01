import { useEffect, useState } from "react";
import {
  Camera,
  ChevronLeft,
  ChevronRight,
  Cpu,
  Maximize,
  Pause,
  Play,
  Square,
  Subtitles,
  Volume2,
  VolumeX,
} from "lucide-react";
import { formatDuration, muxyApi } from "../lib/api";
import type { MpvState } from "../types/muxy";

interface Props {
  initialState: MpvState;
  onStopped: () => void;
}

const SPEEDS = [0.5, 0.75, 1, 1.25, 1.5, 2];

export function MpvControllerBar({ initialState, onStopped }: Props) {
  const [state, setState] = useState<MpvState>(initialState);
  const [seeking, setSeeking] = useState<number | null>(null);
  const [showAdvanced, setShowAdvanced] = useState(false);

  useEffect(() => {
    setState(initialState);
  }, [initialState.itemId]);

  useEffect(() => {
    const timer = window.setInterval(() => {
      muxyApi
        .mpvStatus()
        .then((next) => {
          setState(next);
          if (!next.running) {
            onStopped();
          }
        })
        .catch(() => {});
    }, 450);
    return () => window.clearInterval(timer);
  }, [onStopped]);

  const send = async (action: string, value?: unknown) => {
    try {
      const next = await muxyApi.mpvCommand(action, value);
      setState(next);
      if (action === "stop" || !next.running) {
        onStopped();
      }
    } catch {
      // Ignore transient IPC error while closing
    }
  };

  const pos = seeking ?? state.positionSec;
  const dur = Math.max(state.durationSec, 0);
  const selectedAudio = state.audioTracks.find((t) => t.selected)?.id ?? 1;
  const selectedSub = state.subTracks.find((t) => t.selected)?.id ?? 0;

  return (
    <div className="fixed bottom-4 left-4 right-4 z-40 mx-auto max-w-5xl rounded-3xl border border-white/15 bg-obsidian/95 p-4 shadow-2xl backdrop-blur-xl">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <span className="inline-flex h-2 w-2 rounded-full bg-online" />
            <span className="truncate text-sm font-semibold text-ice">
              {state.title ?? "Playing in mpv"}
            </span>
            <span className="rounded-full bg-white/10 px-2 py-0.5 text-[10px] uppercase tracking-wider text-mutedMeta">
              mpv · {state.hwdec && state.hwdec !== "no" ? `HW ${state.hwdec}` : "SW"}
            </span>
          </div>
          <div className="mt-0.5 text-xs text-mutedMeta">
            {state.deviceName} · Direct Play · {formatDuration(pos * 1000)} /{" "}
            {dur > 0 ? formatDuration(dur * 1000) : "—"}
          </div>
        </div>

        <div className="flex items-center gap-1.5">
          <button
            onClick={() => void send("seek_rel", -10)}
            className="rounded-full border border-white/15 px-2.5 py-1.5 text-xs text-ice hover:bg-white/10"
            title="Back 10s"
          >
            <ChevronLeft className="inline h-3.5 w-3.5" />
            10s
          </button>
          <button
            onClick={() => void send("toggle_pause")}
            className="inline-flex h-9 w-9 items-center justify-center rounded-full bg-ice text-obsidian hover:bg-white"
            title={state.paused ? "Play" : "Pause"}
          >
            {state.paused ? (
              <Play className="h-4 w-4 fill-current" />
            ) : (
              <Pause className="h-4 w-4 fill-current" />
            )}
          </button>
          <button
            onClick={() => void send("seek_rel", 10)}
            className="rounded-full border border-white/15 px-2.5 py-1.5 text-xs text-ice hover:bg-white/10"
            title="Forward 10s"
          >
            10s
            <ChevronRight className="inline h-3.5 w-3.5" />
          </button>
          <button
            onClick={() => void send("fullscreen")}
            className="rounded-full border border-white/15 p-2 text-ice hover:bg-white/10"
            title="Toggle fullscreen"
          >
            <Maximize className="h-3.5 w-3.5" />
          </button>
          <button
            onClick={() => void send("screenshot")}
            className="rounded-full border border-white/15 p-2 text-ice hover:bg-white/10"
            title="Screenshot"
          >
            <Camera className="h-3.5 w-3.5" />
          </button>
          <button
            onClick={() => setShowAdvanced((v) => !v)}
            className={`rounded-full border px-3 py-1.5 text-xs transition ${
              showAdvanced
                ? "border-ice/50 bg-ice/15 text-ice"
                : "border-white/15 text-mutedMeta hover:text-ice"
            }`}
          >
            Tracks & Tune
          </button>
          <button
            onClick={() => void send("stop")}
            className="inline-flex items-center gap-1 rounded-full border border-red-400/25 px-3 py-1.5 text-xs text-red-300 hover:bg-red-950/40"
            title="Stop mpv"
          >
            <Square className="h-3 w-3 fill-current" />
            Stop
          </button>
        </div>
      </div>

      {/* Live scrubbable progress bar */}
      <div className="mt-3 flex items-center gap-3">
        <span className="w-12 text-right font-mono text-[11px] text-mutedMeta">
          {formatDuration(pos * 1000)}
        </span>
        <input
          type="range"
          min={0}
          max={dur > 0 ? dur : 1}
          step={0.5}
          value={Math.min(pos, dur > 0 ? dur : 1)}
          onChange={(e) => setSeeking(Number(e.target.value))}
          onMouseUp={() => {
            if (seeking !== null) {
              void send("seek", seeking);
              setSeeking(null);
            }
          }}
          onTouchEnd={() => {
            if (seeking !== null) {
              void send("seek", seeking);
              setSeeking(null);
            }
          }}
          className="h-1.5 flex-1 cursor-pointer appearance-none rounded-full bg-white/15 accent-white"
        />
        <span className="w-12 font-mono text-[11px] text-mutedMeta">
          {dur > 0 ? formatDuration(dur * 1000) : "0:00"}
        </span>
      </div>

      {/* Tracks, speed, volume, delay, chapters, HW decode */}
      {showAdvanced && (
        <div className="mt-3 grid gap-3 border-t border-white/10 pt-3 sm:grid-cols-2 lg:grid-cols-4">
          {/* Audio track */}
          <label className="space-y-1 text-[11px] text-mutedMeta">
            <span className="flex items-center gap-1 font-medium text-ice/90">
              <Volume2 className="h-3 w-3" /> Audio Track
            </span>
            <select
              value={selectedAudio}
              onChange={(e) => void send("audio_track", Number(e.target.value))}
              className="w-full rounded-xl border border-white/10 bg-slateCard px-2.5 py-1.5 text-xs text-ice focus:outline-none"
            >
              {state.audioTracks.length === 0 ? (
                <option value={1}>Default audio</option>
              ) : (
                state.audioTracks.map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.title}
                  </option>
                ))
              )}
            </select>
          </label>

          {/* Subtitle track */}
          <label className="space-y-1 text-[11px] text-mutedMeta">
            <span className="flex items-center gap-1 font-medium text-ice/90">
              <Subtitles className="h-3 w-3" /> Subtitles
            </span>
            <select
              value={selectedSub}
              onChange={(e) => void send("sub_track", Number(e.target.value))}
              className="w-full rounded-xl border border-white/10 bg-slateCard px-2.5 py-1.5 text-xs text-ice focus:outline-none"
            >
              <option value={0}>Off</option>
              {state.subTracks.map((t) => (
                <option key={t.id} value={t.id}>
                  {t.title}
                  {t.external ? " [External]" : ""}
                </option>
              ))}
            </select>
          </label>

          {/* Speed & HW decode */}
          <div className="space-y-1 text-[11px] text-mutedMeta">
            <span className="font-medium text-ice/90">Speed & Decoder</span>
            <div className="flex gap-1.5">
              <select
                value={state.speed}
                onChange={(e) => void send("speed", Number(e.target.value))}
                className="flex-1 rounded-xl border border-white/10 bg-slateCard px-2.5 py-1.5 text-xs text-ice focus:outline-none"
              >
                {SPEEDS.map((s) => (
                  <option key={s} value={s}>
                    {s}x
                  </option>
                ))}
              </select>
              <button
                onClick={() =>
                  void send(
                    "hwdec",
                    state.hwdec && state.hwdec !== "no" ? "no" : "auto-safe",
                  )
                }
                className="inline-flex items-center gap-1 rounded-xl border border-white/10 bg-slateCard px-2.5 py-1.5 text-xs text-ice hover:bg-white/10"
                title="Toggle GPU hardware decoding"
              >
                <Cpu className="h-3 w-3" />
                {state.hwdec && state.hwdec !== "no" ? "HW" : "SW"}
              </button>
            </div>
          </div>

          {/* Volume boost */}
          <div className="space-y-1 text-[11px] text-mutedMeta">
            <div className="flex items-center justify-between">
              <button
                onClick={() => void send("mute")}
                className="inline-flex items-center gap-1 font-medium text-ice/90 hover:text-white"
              >
                {state.muted ? (
                  <VolumeX className="h-3 w-3 text-red-300" />
                ) : (
                  <Volume2 className="h-3 w-3" />
                )}
                Volume {Math.round(state.volume)}%
              </button>
            </div>
            <input
              type="range"
              min={0}
              max={150}
              value={state.volume}
              onChange={(e) => void send("volume", Number(e.target.value))}
              className="mt-2 h-1.5 w-full cursor-pointer accent-white"
            />
          </div>

          {/* Delay fine-tuning */}
          <div className="flex items-center justify-between gap-2 rounded-xl border border-white/10 bg-slateCard px-2.5 py-1.5 text-[11px] sm:col-span-2">
            <span className="text-mutedMeta">Sub Delay: {state.subDelay.toFixed(1)}s</span>
            <div className="flex gap-1">
              <button
                onClick={() => void send("sub_delay", Number((state.subDelay - 0.1).toFixed(2)))}
                className="rounded-lg border border-white/10 px-2 py-0.5 text-ice hover:bg-white/10"
              >
                -0.1s
              </button>
              <button
                onClick={() => void send("sub_delay", 0)}
                className="rounded-lg border border-white/10 px-2 py-0.5 text-mutedMeta hover:text-ice"
              >
                0
              </button>
              <button
                onClick={() => void send("sub_delay", Number((state.subDelay + 0.1).toFixed(2)))}
                className="rounded-lg border border-white/10 px-2 py-0.5 text-ice hover:bg-white/10"
              >
                +0.1s
              </button>
            </div>
            <span className="text-mutedMeta">Audio: {state.audioDelay.toFixed(1)}s</span>
            <div className="flex gap-1">
              <button
                onClick={() => void send("audio_delay", Number((state.audioDelay - 0.1).toFixed(2)))}
                className="rounded-lg border border-white/10 px-2 py-0.5 text-ice hover:bg-white/10"
              >
                -0.1s
              </button>
              <button
                onClick={() => void send("audio_delay", 0)}
                className="rounded-lg border border-white/10 px-2 py-0.5 text-mutedMeta hover:text-ice"
              >
                0
              </button>
              <button
                onClick={() => void send("audio_delay", Number((state.audioDelay + 0.1).toFixed(2)))}
                className="rounded-lg border border-white/10 px-2 py-0.5 text-ice hover:bg-white/10"
              >
                +0.1s
              </button>
            </div>
          </div>

          {/* Chapters */}
          {state.chapters.length > 0 && (
            <label className="space-y-1 text-[11px] text-mutedMeta sm:col-span-2">
              <span className="font-medium text-ice/90">Chapters ({state.chapters.length})</span>
              <select
                onChange={(e) => void send("seek", Number(e.target.value))}
                defaultValue=""
                className="w-full rounded-xl border border-white/10 bg-slateCard px-2.5 py-1.5 text-xs text-ice focus:outline-none"
              >
                <option value="" disabled>
                  Jump to chapter...
                </option>
                {state.chapters.map((c) => (
                  <option key={c.index} value={c.timeSec}>
                    {formatDuration(c.timeSec * 1000)} — {c.title}
                  </option>
                ))}
              </select>
            </label>
          )}
        </div>
      )}
    </div>
  );
}
