import { Palette, RotateCcw, Sparkles, X } from "lucide-react";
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

interface Props {
  prefs: UiPreferences;
  onChange: (next: UiPreferences) => void;
  onClose: () => void;
}

function SegButton({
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
      className={`rounded-full px-3 py-1.5 text-xs font-medium transition ${
        active
          ? "bg-ice text-obsidian shadow-sm"
          : "bg-slateSurface text-mutedMeta hover:text-ice"
      }`}
    >
      {label}
    </button>
  );
}

export function ThemeLabDrawer({ prefs, onChange, onClose }: Props) {
  const patch = (p: Partial<UiPreferences>) => onChange({ ...prefs, ...p });

  return (
    <div className="fixed bottom-4 right-4 top-20 z-50 flex w-80 flex-col overflow-hidden rounded-mxLg border border-white/15 bg-slateCard/95 shadow-2xl backdrop-blur-xl muxy-enter">
      <div className="flex items-center justify-between border-b border-white/10 px-5 py-3.5">
        <div className="flex items-center gap-2">
          <Palette className="h-4 w-4 text-accent" />
          <div>
            <h3 className="text-sm font-bold text-ice">UI Lab</h3>
            <p className="text-[10px] text-mutedMeta">
              Switch themes & feel live (saved locally)
            </p>
          </div>
        </div>
        <button
          onClick={onClose}
          className="rounded-full p-1.5 text-mutedMeta hover:bg-white/10 hover:text-ice"
          aria-label="Close UI Lab"
        >
          <X className="h-4 w-4" />
        </button>
      </div>

      <div className="flex-1 space-y-5 overflow-y-auto px-5 py-4">
        {/* Palettes */}
        <section className="space-y-2">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-mutedMeta">
            Color Palette
          </div>
          <div className="grid gap-2">
            {THEME_PALETTES.map((t) => {
              const active = prefs.themeId === t.id;
              return (
                <button
                  key={t.id}
                  onClick={() => patch({ themeId: t.id })}
                  className={`flex items-center justify-between rounded-mxSm border px-3 py-2.5 text-left transition ${
                    active
                      ? "border-accent/70 bg-obsidian/70"
                      : "border-white/5 bg-slateSurface/70 hover:border-white/20"
                  }`}
                >
                  <div className="min-w-0">
                    <div className="text-xs font-semibold text-ice">{t.name}</div>
                    <div className="truncate text-[10px] text-mutedMeta">
                      {t.tagline}
                    </div>
                  </div>
                  <div className="ml-2 flex shrink-0 -space-x-1">
                    {t.swatches.map((hex) => (
                      <span
                        key={hex}
                        className="h-4 w-4 rounded-full border border-white/20 shadow"
                        style={{ backgroundColor: hex }}
                      />
                    ))}
                  </div>
                </button>
              );
            })}
          </div>
        </section>

        {/* Hero Layout */}
        <section className="space-y-2">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-mutedMeta">
            Home Layout
          </div>
          <div className="flex flex-wrap gap-1.5">
            {(
              [
                ["carousel", "Carousel"],
                ["spotlight", "Spotlight"],
                ["compact", "Compact"],
              ] as [HeroLayout, string][]
            ).map(([val, label]) => (
              <SegButton
                key={val}
                active={prefs.heroLayout === val}
                label={label}
                onClick={() => patch({ heroLayout: val })}
              />
            ))}
          </div>
        </section>

        {/* Ambient color spill */}
        <section className="space-y-2">
          <div className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-mutedMeta">
            <Sparkles className="h-3 w-3 text-accent" />
            Ambient Glow Spill
          </div>
          <div className="flex flex-wrap gap-1.5">
            {(
              [
                ["off", "Off"],
                ["subtle", "Subtle"],
                ["medium", "Medium"],
                ["cinema", "Cinema"],
              ] as [AmbientLevel, string][]
            ).map(([val, label]) => (
              <SegButton
                key={val}
                active={prefs.ambient === val}
                label={label}
                onClick={() => patch({ ambient: val })}
              />
            ))}
          </div>
        </section>

        {/* Motion */}
        <section className="space-y-2">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-mutedMeta">
            Animations
          </div>
          <div className="flex flex-wrap gap-1.5">
            {(
              [
                ["snappy", "Snappy"],
                ["fluid", "Fluid"],
                ["reduced", "Minimal"],
              ] as [MotionMode, string][]
            ).map(([val, label]) => (
              <SegButton
                key={val}
                active={prefs.motion === val}
                label={label}
                onClick={() => patch({ motion: val })}
              />
            ))}
          </div>
        </section>

        {/* Radius */}
        <section className="space-y-2">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-mutedMeta">
            Corners
          </div>
          <div className="flex flex-wrap gap-1.5">
            {(
              [
                ["soft", "Soft"],
                ["balanced", "Balanced"],
                ["sharp", "Sharp"],
              ] as [RadiusMode, string][]
            ).map(([val, label]) => (
              <SegButton
                key={val}
                active={prefs.radius === val}
                label={label}
                onClick={() => patch({ radius: val })}
              />
            ))}
          </div>
        </section>

        {/* Grid density */}
        <section className="space-y-2">
          <div className="text-[11px] font-semibold uppercase tracking-wider text-mutedMeta">
            Shelf Density
          </div>
          <div className="flex flex-wrap gap-1.5">
            {(
              [
                ["cozy", "Cozy"],
                ["standard", "Standard"],
                ["dense", "Dense"],
              ] as [GridDensity, string][]
            ).map(([val, label]) => (
              <SegButton
                key={val}
                active={prefs.density === val}
                label={label}
                onClick={() => patch({ density: val })}
              />
            ))}
          </div>
        </section>
      </div>

      <div className="border-t border-white/10 px-5 py-3">
        <button
          onClick={() => onChange(DEFAULT_UI_PREFS)}
          className="inline-flex w-full items-center justify-center gap-1.5 rounded-full border border-white/10 bg-slateSurface py-2 text-xs text-mutedMeta transition hover:border-white/25 hover:text-ice"
        >
          <RotateCcw className="h-3.5 w-3.5" />
          Reset to Defaults
        </button>
      </div>
    </div>
  );
}
