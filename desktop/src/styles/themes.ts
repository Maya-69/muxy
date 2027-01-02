export type ThemeId =
  | "midnight-gold"
  | "sunset-ambient"
  | "obsidian-ice"
  | "noir-cream"
  | "cinema-ember"
  | "nordic-teal"
  | "aurora-violet";

export type MotionMode = "snappy" | "fluid" | "reduced";
export type RadiusMode = "soft" | "balanced" | "sharp";
export type HeroLayout = "carousel" | "spotlight" | "compact";
export type AmbientLevel = "off" | "subtle" | "medium" | "cinema";
export type GridDensity = "cozy" | "standard" | "dense";

export interface ThemePalette {
  id: ThemeId;
  name: string;
  tagline: string;
  swatches: [string, string, string];
  vars: Record<string, string>;
}

export interface UiPreferences {
  themeId: ThemeId;
  motion: MotionMode;
  radius: RadiusMode;
  heroLayout: HeroLayout;
  ambient: AmbientLevel;
  density: GridDensity;
}

export const DEFAULT_UI_PREFS: UiPreferences = {
  themeId: "obsidian-ice",
  motion: "fluid",
  radius: "soft",
  heroLayout: "carousel",
  ambient: "medium",
  density: "standard",
};

export const THEME_PALETTES: ThemePalette[] = [
  {
    id: "midnight-gold",
    name: "Midnight Gold",
    tagline: "Ref #1 · Slate & amber stars",
    swatches: ["#11161C", "#202933", "#F5C451"],
    vars: {
      "--mx-bg-rgb": "17 22 28",
      "--mx-sidebar-rgb": "14 19 24",
      "--mx-surface-rgb": "24 31 39",
      "--mx-card-rgb": "32 41 51",
      "--mx-text-rgb": "241 245 249",
      "--mx-muted-rgb": "143 156 171",
      "--mx-accent-rgb": "245 196 81",
      "--mx-accent-ink-rgb": "17 22 28",
      "--mx-online-rgb": "74 222 128",
      "--mx-offline-rgb": "107 114 128",
      "--mx-glow-a": "245 158 11",
      "--mx-glow-b": "56 189 248",
    },
  },
  {
    id: "sunset-ambient",
    name: "Sunset Ambient",
    tagline: "Ref #2 · Plum dusk & warm halo",
    swatches: ["#14111B", "#272034", "#F4B860"],
    vars: {
      "--mx-bg-rgb": "20 17 27",
      "--mx-sidebar-rgb": "16 13 22",
      "--mx-surface-rgb": "29 24 39",
      "--mx-card-rgb": "39 32 52",
      "--mx-text-rgb": "246 241 250",
      "--mx-muted-rgb": "160 149 178",
      "--mx-accent-rgb": "244 184 96",
      "--mx-accent-ink-rgb": "20 17 27",
      "--mx-online-rgb": "74 222 128",
      "--mx-offline-rgb": "120 112 135",
      "--mx-glow-a": "251 146 60",
      "--mx-glow-b": "192 132 252",
    },
  },
  {
    id: "obsidian-ice",
    name: "Obsidian Ice",
    tagline: "Pure monochrome minimalism",
    swatches: ["#0D1014", "#1F2731", "#E6EDF3"],
    vars: {
      "--mx-bg-rgb": "13 16 20",
      "--mx-sidebar-rgb": "10 13 17",
      "--mx-surface-rgb": "22 27 34",
      "--mx-card-rgb": "31 39 49",
      "--mx-text-rgb": "230 237 243",
      "--mx-muted-rgb": "141 152 165",
      "--mx-accent-rgb": "230 237 243",
      "--mx-accent-ink-rgb": "13 16 20",
      "--mx-online-rgb": "74 222 128",
      "--mx-offline-rgb": "107 114 128",
      "--mx-glow-a": "148 163 184",
      "--mx-glow-b": "96 165 250",
    },
  },
  {
    id: "noir-cream",
    name: "Noir Cream",
    tagline: "Pitch black OLED & vintage bone cream",
    swatches: ["#000000", "#161614", "#F1EDE1"],
    vars: {
      "--mx-bg-rgb": "0 0 0",
      "--mx-sidebar-rgb": "5 5 5",
      "--mx-surface-rgb": "14 14 13",
      "--mx-card-rgb": "22 22 20",
      "--mx-text-rgb": "241 237 225",
      "--mx-muted-rgb": "154 149 135",
      "--mx-accent-rgb": "241 237 225",
      "--mx-accent-ink-rgb": "0 0 0",
      "--mx-online-rgb": "74 222 128",
      "--mx-offline-rgb": "107 104 96",
      "--mx-glow-a": "234 226 204",
      "--mx-glow-b": "138 130 114",
    },
  },
  {
    id: "cinema-ember",
    name: "Cinema Ember",
    tagline: "Warm espresso & theater coral",
    swatches: ["#121010", "#27211F", "#FF8C42"],
    vars: {
      "--mx-bg-rgb": "18 16 16",
      "--mx-sidebar-rgb": "14 12 12",
      "--mx-surface-rgb": "28 24 23",
      "--mx-card-rgb": "39 33 31",
      "--mx-text-rgb": "248 242 238",
      "--mx-muted-rgb": "168 153 145",
      "--mx-accent-rgb": "255 140 66",
      "--mx-accent-ink-rgb": "18 16 16",
      "--mx-online-rgb": "74 222 128",
      "--mx-offline-rgb": "124 114 110",
      "--mx-glow-a": "249 115 22",
      "--mx-glow-b": "239 68 68",
    },
  },
  {
    id: "nordic-teal",
    name: "Nordic Teal",
    tagline: "Midnight fjord & seafoam",
    swatches: ["#0E1518", "#1F2E35", "#2DD4BF"],
    vars: {
      "--mx-bg-rgb": "14 21 24",
      "--mx-sidebar-rgb": "11 17 20",
      "--mx-surface-rgb": "22 33 38",
      "--mx-card-rgb": "31 46 53",
      "--mx-text-rgb": "236 248 247",
      "--mx-muted-rgb": "138 164 170",
      "--mx-accent-rgb": "45 212 191",
      "--mx-accent-ink-rgb": "14 21 24",
      "--mx-online-rgb": "74 222 128",
      "--mx-offline-rgb": "100 116 124",
      "--mx-glow-a": "45 212 191",
      "--mx-glow-b": "56 189 248",
    },
  },
  {
    id: "aurora-violet",
    name: "Aurora Violet",
    tagline: "Anime night indigo & soft iris",
    swatches: ["#0F101A", "#22253A", "#A78BFA"],
    vars: {
      "--mx-bg-rgb": "15 16 26",
      "--mx-sidebar-rgb": "12 13 21",
      "--mx-surface-rgb": "23 25 40",
      "--mx-card-rgb": "34 37 58",
      "--mx-text-rgb": "240 241 255",
      "--mx-muted-rgb": "146 150 182",
      "--mx-accent-rgb": "167 139 250",
      "--mx-accent-ink-rgb": "15 16 26",
      "--mx-online-rgb": "74 222 128",
      "--mx-offline-rgb": "110 113 140",
      "--mx-glow-a": "167 139 250",
      "--mx-glow-b": "244 114 182",
    },
  },
];

const MOTION_VARS: Record<MotionMode, { dur: string; ease: string; scale: string }> = {
  snappy: { dur: "160ms", ease: "cubic-bezier(0.2, 0.8, 0.2, 1)", scale: "1.025" },
  fluid: { dur: "300ms", ease: "cubic-bezier(0.22, 1, 0.36, 1)", scale: "1.038" },
  reduced: { dur: "1ms", ease: "linear", scale: "1" },
};

const RADIUS_VARS: Record<RadiusMode, { r: string; lg: string; sm: string }> = {
  soft: { r: "18px", lg: "26px", sm: "12px" },
  balanced: { r: "13px", lg: "18px", sm: "9px" },
  sharp: { r: "7px", lg: "10px", sm: "5px" },
};

const AMBIENT_OPACITY: Record<AmbientLevel, string> = {
  off: "0",
  subtle: "0.34",
  medium: "0.62",
  cinema: "0.9",
};

const STORAGE_KEY = "muxy_ui_prefs_v1";

export function loadUiPrefs(): UiPreferences {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_UI_PREFS;
    const parsed = JSON.parse(raw) as Partial<UiPreferences>;
    return {
      ...DEFAULT_UI_PREFS,
      ...parsed,
    };
  } catch {
    return DEFAULT_UI_PREFS;
  }
}

export function saveUiPrefs(prefs: UiPreferences) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // Ignore storage quota errors
  }
}

export function applyUiPrefsToDom(prefs: UiPreferences) {
  const root = document.documentElement;
  const palette =
    THEME_PALETTES.find((t) => t.id === prefs.themeId) ?? THEME_PALETTES[0];
  Object.entries(palette.vars).forEach(([k, v]) => root.style.setProperty(k, v));

  const m = MOTION_VARS[prefs.motion] ?? MOTION_VARS.fluid;
  root.style.setProperty("--mx-dur", m.dur);
  root.style.setProperty("--mx-ease", m.ease);
  root.style.setProperty("--mx-hover-scale", m.scale);
  root.dataset.motion = prefs.motion;

  const rad = RADIUS_VARS[prefs.radius] ?? RADIUS_VARS.soft;
  root.style.setProperty("--mx-radius", rad.r);
  root.style.setProperty("--mx-radius-lg", rad.lg);
  root.style.setProperty("--mx-radius-sm", rad.sm);

  root.style.setProperty(
    "--mx-ambient-opacity",
    AMBIENT_OPACITY[prefs.ambient] ?? "0.62",
  );
}
