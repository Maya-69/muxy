import { useEffect, useState } from "react";
import {
  AlertTriangle,
  Check,
  FolderOpen,
  HardDrive,
  Palette,
  RotateCcw,
  SlidersHorizontal,
  Sparkles,
  Tv,
} from "lucide-react";
import {
  DEFAULT_UI_PREFS,
  THEME_PALETTES,
  type AmbientLevel,
  type GridDensity,
  type HeroLayout,
  type MotionMode,
  type RadiusMode,
  type UiPreferences,
} from "../styles/themes";
import { muxyApi } from "../lib/api";
import type {
  AdvancedSettings,
  EnrichReport,
  MuxySettings,
  NodeStatus,
} from "../types/muxy";

type SettingsSection = "appearance" | "metadata" | "system" | "advanced";

interface Props {
  prefs: UiPreferences;
  onPrefsChange: (next: UiPreferences) => void;
  settings: MuxySettings | null;
  status: NodeStatus | null;
  tmdbKeyInput: string;
  onTmdbKeyInputChange: (val: string) => void;
  onSaveTmdbKey: () => void;
  onEnrichMetadata: (force: boolean) => void;
  enriching: boolean;
  enrichReport: EnrichReport | null;
  busy: boolean;
  onSettingsUpdated: () => void;
}

function SegOption({
  active,
  label,
  onClick,
}: {
  active: boolean;
  label: string;
  onClick: () => void;
}) {
  return (
    <button
      onClick={onClick}
      className={`rounded-full px-3.5 py-1.5 text-xs font-medium transition ${
        active
          ? "bg-ice text-obsidian shadow-sm"
          : "border border-white/10 bg-obsidian/60 text-mutedMeta hover:border-white/25 hover:text-ice"
      }`}
    >
      {label}
    </button>
  );
}

export function SettingsView({
  prefs,
  onPrefsChange,
  settings,
  status,
  tmdbKeyInput,
  onTmdbKeyInputChange,
  onSaveTmdbKey,
  onEnrichMetadata,
  enriching,
  enrichReport,
  busy,
  onSettingsUpdated,
}: Props) {
  const [section, setSection] = useState<SettingsSection>("appearance");
  const [advDraft, setAdvDraft] = useState<AdvancedSettings | null>(
    settings?.advanced ?? null,
  );
  const [advMsg, setAdvMsg] = useState<string | null>(null);
  const [dlPathInput, setDlPathInput] = useState<string>(
    settings?.downloadDir ?? "",
  );
  const patch = (p: Partial<UiPreferences>) => onPrefsChange({ ...prefs, ...p });

  useEffect(() => {
    if (settings?.advanced && !advDraft) {
      setAdvDraft(settings.advanced);
    }
    if (settings?.downloadDir && !dlPathInput) {
      setDlPathInput(settings.downloadDir);
    }
  }, [settings]);

  const handleBrowseDownloadDir = async () => {
    const picked = await muxyApi.pickFolder();
    if (!picked) return;
    setDlPathInput(picked);
    try {
      await muxyApi.setDownloadDir(picked);
      setAdvDraft((d) => (d ? { ...d, downloadDir: picked } : d));
      setAdvMsg(`Download folder updated to ${picked}`);
      onSettingsUpdated();
    } catch (e) {
      setAdvMsg(String(e));
    }
  };

  const handleSaveDownloadDir = async () => {
    if (!dlPathInput.trim()) return;
    try {
      const saved = await muxyApi.setDownloadDir(dlPathInput.trim());
      setDlPathInput(saved);
      setAdvDraft((d) => (d ? { ...d, downloadDir: saved } : d));
      setAdvMsg(`Download folder saved: ${saved}`);
      onSettingsUpdated();
    } catch (e) {
      setAdvMsg(String(e));
    }
  };

  const handleResetDownloadDir = async () => {
    try {
      const def = await muxyApi.resetDownloadDir();
      setDlPathInput(def);
      setAdvDraft((d) => (d ? { ...d, downloadDir: def } : d));
      setAdvMsg(`Reset download folder to default: ${def}`);
      onSettingsUpdated();
    } catch (e) {
      setAdvMsg(String(e));
    }
  };

  const handleSaveAdvanced = async () => {
    if (!advDraft) return;
    try {
      const saved = await muxyApi.saveAdvancedSettings(advDraft);
      setAdvDraft(saved);
      setDlPathInput(saved.downloadDir);
      setAdvMsg("Advanced settings saved.");
      onSettingsUpdated();
    } catch (e) {
      setAdvMsg(String(e));
    }
  };

  const handleResetAdvanced = async () => {
    try {
      const saved = await muxyApi.resetAdvancedSettings();
      setAdvDraft(saved);
      setDlPathInput(saved.downloadDir);
      setAdvMsg("Advanced settings reset to defaults.");
      onSettingsUpdated();
    } catch (e) {
      setAdvMsg(String(e));
    }
  };

  return (
    <div className="space-y-6 muxy-enter">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold tracking-tight">Settings</h1>
          <p className="mt-1 text-sm text-mutedMeta">
            Customize appearance, artwork sources, and local playback defaults.
          </p>
        </div>

        {/* Organized section pills */}
        <div className="flex flex-wrap items-center gap-1.5 rounded-full border border-white/10 bg-slateSurface p-1">
          {(
            [
              ["appearance", "Appearance", Palette],
              ["metadata", "Metadata & Artwork", Sparkles],
              ["system", "Playback & Storage", HardDrive],
              ["advanced", "Advanced", SlidersHorizontal],
            ] as [SettingsSection, string, typeof Palette][]
          ).map(([id, label, Icon]) => {
            const active = section === id;
            return (
              <button
                key={id}
                onClick={() => setSection(id)}
                className={`inline-flex items-center gap-1.5 rounded-full px-4 py-1.5 text-xs font-medium transition ${
                  active
                    ? "bg-ice text-obsidian shadow-sm"
                    : "text-mutedMeta hover:text-ice"
                }`}
              >
                <Icon className="h-3.5 w-3.5" />
                {label}
              </button>
            );
          })}
        </div>
      </div>

      {/* APPEARANCE SECTION (Built-in UI Lab — no popup!) */}
      {section === "appearance" && (
        <div className="space-y-5">
          <section className="muxy-card-surface border border-white/10 p-6">
            <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
              <div>
                <h2 className="text-base font-semibold text-ice">Color Theme</h2>
                <p className="text-xs text-mutedMeta">
                  Default is <strong>Obsidian Ice</strong>. Your pick is saved
                  locally as your personal default.
                </p>
              </div>
              <button
                onClick={() => onPrefsChange(DEFAULT_UI_PREFS)}
                className="inline-flex items-center gap-1.5 rounded-full border border-white/15 bg-obsidian/50 px-3.5 py-1.5 text-xs text-mutedMeta transition hover:border-white/30 hover:text-ice"
              >
                <RotateCcw className="h-3 w-3" />
                Reset Defaults
              </button>
            </div>

            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
              {THEME_PALETTES.map((palette) => {
                const active = prefs.themeId === palette.id;
                return (
                  <button
                    key={palette.id}
                    onClick={() => patch({ themeId: palette.id })}
                    className={`group relative flex flex-col gap-3 rounded-mx border p-4 text-left transition ${
                      active
                        ? "border-accent bg-obsidian/80 shadow-lg"
                        : "border-white/10 bg-slateSurface/70 hover:border-white/25"
                    }`}
                  >
                    <div className="flex items-center justify-between">
                      <div className="flex -space-x-1.5">
                        {palette.swatches.map((hex) => (
                          <span
                            key={hex}
                            className="h-6 w-6 rounded-full border-2 border-obsidian shadow"
                            style={{ backgroundColor: hex }}
                          />
                        ))}
                      </div>
                      {active && (
                        <span className="flex h-5 w-5 items-center justify-center rounded-full bg-accent text-accentInk">
                          <Check className="h-3 w-3 stroke-[3]" />
                        </span>
                      )}
                    </div>
                    <div>
                      <div className="text-sm font-semibold text-ice">
                        {palette.name}
                      </div>
                      <div className="mt-0.5 text-[11px] text-mutedMeta">
                        {palette.tagline}
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          </section>

          {/* Layout, Ambient Glow, Motion, Corners, Density */}
          <div className="grid gap-5 lg:grid-cols-2">
            <section className="muxy-card-surface space-y-5 border border-white/10 p-6">
              <div>
                <h2 className="text-sm font-semibold text-ice">
                  Layout & Spacing
                </h2>
                <p className="text-xs text-mutedMeta">
                  Tune how your home feed and poster grid feel.
                </p>
              </div>

              <div className="space-y-2">
                <div className="text-[11px] font-semibold uppercase tracking-wider text-mutedMeta">
                  Home Hero Style
                </div>
                <div className="flex flex-wrap gap-2">
                  {(
                    [
                      ["carousel", "Stacked Carousel"],
                      ["spotlight", "Wide Spotlight"],
                      ["compact", "Compact (No Hero)"],
                    ] as [HeroLayout, string][]
                  ).map(([val, label]) => (
                    <SegOption
                      key={val}
                      active={prefs.heroLayout === val}
                      label={label}
                      onClick={() => patch({ heroLayout: val })}
                    />
                  ))}
                </div>
              </div>

              <div className="space-y-2">
                <div className="text-[11px] font-semibold uppercase tracking-wider text-mutedMeta">
                  Poster Density
                </div>
                <div className="flex flex-wrap gap-2">
                  {(
                    [
                      ["cozy", "Cozy"],
                      ["standard", "Standard"],
                      ["dense", "Dense"],
                    ] as [GridDensity, string][]
                  ).map(([val, label]) => (
                    <SegOption
                      key={val}
                      active={prefs.density === val}
                      label={label}
                      onClick={() => patch({ density: val })}
                    />
                  ))}
                </div>
              </div>

              <div className="space-y-2">
                <div className="text-[11px] font-semibold uppercase tracking-wider text-mutedMeta">
                  Corner Roundness
                </div>
                <div className="flex flex-wrap gap-2">
                  {(
                    [
                      ["soft", "Soft"],
                      ["balanced", "Balanced"],
                      ["sharp", "Sharp"],
                    ] as [RadiusMode, string][]
                  ).map(([val, label]) => (
                    <SegOption
                      key={val}
                      active={prefs.radius === val}
                      label={label}
                      onClick={() => patch({ radius: val })}
                    />
                  ))}
                </div>
              </div>
            </section>

            <section className="muxy-card-surface space-y-5 border border-white/10 p-6">
              <div>
                <h2 className="text-sm font-semibold text-ice">
                  Motion & Player Ambilight
                </h2>
                <p className="text-xs text-mutedMeta">
                  Control color spill behind the inline player and transitions.
                </p>
              </div>

              <div className="space-y-2">
                <div className="text-[11px] font-semibold uppercase tracking-wider text-mutedMeta">
                  Ambient Color Spill
                </div>
                <div className="flex flex-wrap gap-2">
                  {(
                    [
                      ["off", "Off"],
                      ["subtle", "Subtle"],
                      ["medium", "Medium"],
                      ["cinema", "Cinema"],
                    ] as [AmbientLevel, string][]
                  ).map(([val, label]) => (
                    <SegOption
                      key={val}
                      active={prefs.ambient === val}
                      label={label}
                      onClick={() => patch({ ambient: val })}
                    />
                  ))}
                </div>
              </div>

              <div className="space-y-2">
                <div className="text-[11px] font-semibold uppercase tracking-wider text-mutedMeta">
                  UI Animations
                </div>
                <div className="flex flex-wrap gap-2">
                  {(
                    [
                      ["snappy", "Snappy"],
                      ["fluid", "Fluid"],
                      ["reduced", "Minimal"],
                    ] as [MotionMode, string][]
                  ).map(([val, label]) => (
                    <SegOption
                      key={val}
                      active={prefs.motion === val}
                      label={label}
                      onClick={() => patch({ motion: val })}
                    />
                  ))}
                </div>
              </div>

              {/* Live Ambient Preview Strip */}
              <div className="relative overflow-hidden rounded-mxSm border border-white/10 bg-obsidian p-4">
                <div
                  className="muxy-player-ambient-backdrop"
                  style={{
                    background:
                      "radial-gradient(circle at 20% 50%, rgb(var(--mx-glow-a)), transparent 60%), radial-gradient(circle at 80% 50%, rgb(var(--mx-glow-b)), transparent 60%)",
                  }}
                />
                <div className="relative flex items-center gap-3">
                  <div className="flex h-10 w-16 items-center justify-center rounded-lg bg-black/70 ring-1 ring-white/15">
                    <Tv className="h-4 w-4 text-accent" />
                  </div>
                  <div className="text-xs">
                    <div className="font-semibold text-ice">
                      Live Ambilight Preview
                    </div>
                    <div className="text-[11px] text-mutedMeta">
                      Glow strength: <span className="capitalize text-ice">{prefs.ambient}</span>
                    </div>
                  </div>
                </div>
              </div>
            </section>
          </div>
        </div>
      )}

      {/* METADATA SECTION */}
      {section === "metadata" && (
        <section className="muxy-card-surface space-y-5 border border-white/10 p-6">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="text-base font-semibold text-ice">
                Metadata & Artwork Sources
              </h2>
              <p className="text-xs text-mutedMeta">
                Paired devices automatically share cached posters and TMDB keys
                over your private LAN / Tailscale network.
              </p>
            </div>
            <span
              className={`rounded-full px-3 py-1 text-xs font-medium ${
                settings?.tmdbConfigured
                  ? "bg-online/15 text-online"
                  : "bg-amber-500/15 text-amber-300"
              }`}
            >
              {settings?.tmdbConfigured
                ? `TMDB Key Active (${settings.tmdbSource})`
                : "TMDB Key Required for Movies / Series"}
            </span>
          </div>

          <div className="rounded-mxSm border border-white/10 bg-obsidian/45 p-4 text-xs leading-relaxed text-mutedMeta">
            <strong>Anime (AniList GraphQL)</strong> needs{" "}
            <strong>no API key</strong>. For <strong>Movies & Series</strong>,
            paste your free <span className="text-ice">TMDB v3 API key</span>{" "}
            below — stored locally in SQLite and never committed to Git.
          </div>

          <div className="flex flex-col gap-3 sm:flex-row">
            <input
              type="password"
              value={tmdbKeyInput}
              onChange={(e) => onTmdbKeyInputChange(e.target.value)}
              placeholder={
                settings?.tmdbConfigured
                  ? "Enter new TMDB key to replace (or blank to clear)"
                  : "Paste your TMDB v3 API key..."
              }
              className="flex-1 rounded-full border border-white/10 bg-obsidian px-4 py-2.5 text-xs text-ice placeholder:text-mutedMeta focus:border-accent/50 focus:outline-none"
            />
            <button
              onClick={onSaveTmdbKey}
              disabled={busy}
              className="rounded-full bg-ice px-6 py-2.5 text-xs font-semibold text-obsidian transition hover:bg-accent hover:text-accentInk disabled:opacity-50"
            >
              Save Key
            </button>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 border-t border-white/10 pt-4">
            <div className="text-xs text-mutedMeta">
              Video frame thumbnails (<strong>ffmpeg</strong>):{" "}
              <span
                className={
                  settings?.ffmpegAvailable ? "text-online" : "text-amber-300"
                }
              >
                {settings?.ffmpegAvailable ? "Detected" : "Not found in PATH"}
              </span>
            </div>
            <div className="flex gap-2">
              <button
                onClick={() => onEnrichMetadata(false)}
                disabled={enriching}
                className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-obsidian/50 px-4 py-2 text-xs text-ice hover:bg-white/10 disabled:opacity-50"
              >
                <Sparkles
                  className={`h-3.5 w-3.5 ${enriching ? "animate-pulse" : ""}`}
                />
                {enriching ? "Enriching..." : "Enrich Missing"}
              </button>
              <button
                onClick={() => onEnrichMetadata(true)}
                disabled={enriching}
                className="inline-flex items-center gap-2 rounded-full bg-ice px-4 py-2 text-xs font-semibold text-obsidian hover:bg-accent hover:text-accentInk disabled:opacity-50"
              >
                Refresh All Artwork
              </button>
            </div>
          </div>

          {enrichReport && (
            <div className="rounded-mxSm border border-white/10 bg-obsidian/50 px-4 py-3 text-xs text-mutedMeta">
              Matched{" "}
              <strong className="text-ice">{enrichReport.enriched}</strong> ·
              Thumbnails{" "}
              <strong className="text-ice">{enrichReport.thumbnails}</strong> ·
              Skipped{" "}
              <strong className="text-ice">{enrichReport.skipped}</strong>
              {enrichReport.tmdbKeyMissing && (
                <span className="ml-2 text-amber-300">
                  (TMDB key missing — skipped Movies/Series lookup)
                </span>
              )}
              {enrichReport.errors.length > 0 && (
                <div className="mt-1 text-red-300">
                  {enrichReport.errors.slice(0, 3).join(" · ")}
                </div>
              )}
            </div>
          )}
        </section>
      )}

      {/* PLAYBACK & STORAGE SECTION (with editable Download Path — Bug #3!) */}
      {section === "system" && (
        <div className="space-y-4">
          <div className="grid gap-4 md:grid-cols-2">
            <div className="muxy-card-surface space-y-2 border border-white/10 p-5">
              <div className="text-[11px] font-semibold uppercase tracking-wider text-mutedMeta">
                This Device
              </div>
              <div className="text-base font-bold text-ice">
                {status?.deviceName ?? settings?.deviceName ?? "Muxy Desktop"}
              </div>
              <div className="text-xs text-mutedMeta">
                Platform: <span className="capitalize text-ice">{status?.platform ?? "desktop"}</span> · Version{" "}
                <span className="text-ice">{status?.version ?? "0.1.1"}</span>
              </div>
              <div className="text-xs text-mutedMeta">
                Network:{" "}
                <span className="text-ice">
                  {status?.tailscaleIp
                    ? `Tailscale ${status.tailscaleIp}:${status.listenPort}`
                    : `LAN Port ${status?.listenPort ?? 47820}`}
                </span>
              </div>
            </div>

            <div className="muxy-card-surface space-y-2 border border-white/10 p-5">
              <div className="text-[11px] font-semibold uppercase tracking-wider text-mutedMeta">
                Engine Status
              </div>
              <div className="text-xs text-mutedMeta">
                Transfers: <span className="text-online">Built-in aria2c sidecar</span> with crash-resume
              </div>
              <div className="text-xs text-mutedMeta">
                Playback:{" "}
                <span className="text-online">mpv GPU Direct Play</span> + inline HTML5 player
              </div>
              <div className="text-xs text-mutedMeta">
                Metadata:{" "}
                <span className={settings?.ffmpegAvailable ? "text-online" : "text-amber-300"}>
                  {settings?.ffmpegAvailable ? "ffmpeg detected" : "ffmpeg not found in PATH"}
                </span>
              </div>
            </div>
          </div>

          <section className="muxy-card-surface space-y-3 border border-white/10 p-5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h2 className="text-sm font-semibold text-ice">Default Download Save Path</h2>
                <p className="text-xs text-mutedMeta">
                  Where downloaded movies, episodes, and transfers from other devices are saved.
                </p>
              </div>
              <button
                onClick={() => void handleResetDownloadDir()}
                className="inline-flex items-center gap-1.5 rounded-full border border-white/15 bg-obsidian/50 px-3 py-1.5 text-xs text-mutedMeta hover:text-ice"
              >
                <RotateCcw className="h-3 w-3" />
                Reset Default
              </button>
            </div>
            <div className="flex flex-col gap-2 sm:flex-row">
              <input
                value={dlPathInput}
                onChange={(e) => setDlPathInput(e.target.value)}
                placeholder={settings?.defaultDownloadDir ?? "Downloads/muxy"}
                className="flex-1 rounded-full border border-white/10 bg-obsidian px-4 py-2 font-mono text-xs text-ice focus:border-accent/50 focus:outline-none"
              />
              <button
                onClick={() => void handleBrowseDownloadDir()}
                className="inline-flex items-center justify-center gap-1.5 rounded-full border border-white/15 bg-slateSurface px-4 py-2 text-xs text-ice hover:border-white/30"
              >
                <FolderOpen className="h-3.5 w-3.5" />
                Browse
              </button>
              <button
                onClick={() => void handleSaveDownloadDir()}
                className="rounded-full bg-ice px-5 py-2 text-xs font-semibold text-obsidian hover:bg-accent hover:text-accentInk"
              >
                Save Path
              </button>
            </div>
            {advMsg && <div className="text-xs text-online">{advMsg}</div>}
          </section>
        </div>
      )}

      {/* ADVANCED SETTINGS (Warning banner + tuning knobs + Reset to Defaults — Bug #11!) */}
      {section === "advanced" && advDraft && (
        <section className="muxy-card-surface space-y-5 border border-white/10 p-6">
          <div className="flex items-start gap-3 rounded-mxSm border border-amber-400/35 bg-amber-500/10 p-4 text-xs text-amber-200">
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-300" />
            <div>
              <div className="font-semibold text-amber-200">
                Advanced Options — Proceed Carefully
              </div>
              <p className="mt-0.5 text-amber-200/80">
                Changing transfer streams, chunk sizes, or mpv flags can affect performance or break playback on some machines. Use <strong>Reset to Defaults</strong> anytime to recover.
              </p>
            </div>
          </div>

          <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
            <label className="block space-y-1.5 text-xs">
              <span className="font-medium text-ice">Parallel Transfer Streams</span>
              <input
                type="number"
                min={0}
                max={16}
                value={advDraft.transferStreams}
                onChange={(e) =>
                  setAdvDraft({ ...advDraft, transferStreams: Math.max(0, Math.min(16, Number(e.target.value) || 0)) })
                }
                className="w-full rounded-full border border-white/10 bg-obsidian px-4 py-2 text-xs text-ice focus:outline-none"
              />
              <span className="text-[10px] text-mutedMeta">0 = Auto (2 LAN / 4 Tailscale), max 16</span>
            </label>

            <label className="block space-y-1.5 text-xs">
              <span className="font-medium text-ice">HTTP Range Chunk Size (KiB)</span>
              <input
                type="number"
                min={64}
                max={4096}
                step={64}
                value={advDraft.streamChunkKib}
                onChange={(e) =>
                  setAdvDraft({ ...advDraft, streamChunkKib: Math.max(64, Math.min(4096, Number(e.target.value) || 512)) })
                }
                className="w-full rounded-full border border-white/10 bg-obsidian px-4 py-2 text-xs text-ice focus:outline-none"
              />
              <span className="text-[10px] text-mutedMeta">Default: 512 KiB (64–4096 KiB)</span>
            </label>

            <label className="block space-y-1.5 text-xs">
              <span className="font-medium text-ice">Peer Heartbeat Interval (sec)</span>
              <input
                type="number"
                min={5}
                max={60}
                value={advDraft.heartbeatSecs}
                onChange={(e) =>
                  setAdvDraft({ ...advDraft, heartbeatSecs: Math.max(5, Math.min(60, Number(e.target.value) || 10)) })
                }
                className="w-full rounded-full border border-white/10 bg-obsidian px-4 py-2 text-xs text-ice focus:outline-none"
              />
              <span className="text-[10px] text-mutedMeta">Default: 10s (5–60s)</span>
            </label>

            <label className="block space-y-1.5 text-xs">
              <span className="font-medium text-ice">mpv Hardware Decoding</span>
              <select
                value={advDraft.mpvHwdec}
                onChange={(e) =>
                  setAdvDraft({
                    ...advDraft,
                    mpvHwdec: e.target.value as AdvancedSettings["mpvHwdec"],
                  })
                }
                className="w-full rounded-full border border-white/10 bg-obsidian px-4 py-2 text-xs text-ice focus:outline-none"
              >
                <option value="auto-safe">auto-safe (Recommended)</option>
                <option value="auto">auto (Aggressive GPU)</option>
                <option value="no">no (Software CPU only)</option>
              </select>
            </label>

            <label className="block space-y-1.5 text-xs sm:col-span-2">
              <span className="font-medium text-ice">Extra mpv CLI Flags</span>
              <input
                value={advDraft.mpvExtraArgs}
                onChange={(e) =>
                  setAdvDraft({ ...advDraft, mpvExtraArgs: e.target.value })
                }
                placeholder="e.g. --volume-max=200 --sub-font-size=44"
                className="w-full rounded-full border border-white/10 bg-obsidian px-4 py-2 font-mono text-xs text-ice placeholder:text-mutedMeta focus:outline-none"
              />
            </label>
          </div>

          <div className="flex flex-wrap gap-6 border-t border-white/10 pt-4 text-xs text-ice">
            <label className="flex cursor-pointer items-center gap-2">
              <input
                type="checkbox"
                checked={advDraft.autoPlayNext}
                onChange={(e) =>
                  setAdvDraft({ ...advDraft, autoPlayNext: e.target.checked })
                }
                className="h-4 w-4 accent-white"
              />
              <span>Auto-play next episode</span>
            </label>
            <label className="flex cursor-pointer items-center gap-2">
              <input
                type="checkbox"
                checked={advDraft.autoEnrichOnScan}
                onChange={(e) =>
                  setAdvDraft({ ...advDraft, autoEnrichOnScan: e.target.checked })
                }
                className="h-4 w-4 accent-white"
              />
              <span>Auto-fetch metadata &amp; thumbnails after scan</span>
            </label>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 border-t border-white/10 pt-4">
            <button
              onClick={() => void handleResetAdvanced()}
              className="inline-flex items-center gap-1.5 rounded-full border border-white/15 bg-obsidian/50 px-4 py-2 text-xs text-mutedMeta hover:border-white/30 hover:text-ice"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              Reset to Defaults
            </button>
            <button
              onClick={() => void handleSaveAdvanced()}
              className="rounded-full bg-ice px-6 py-2 text-xs font-semibold text-obsidian hover:bg-accent hover:text-accentInk"
            >
              Save Advanced Settings
            </button>
          </div>

          {advMsg && <div className="text-xs text-online">{advMsg}</div>}
        </section>
      )}
    </div>
  );
}
