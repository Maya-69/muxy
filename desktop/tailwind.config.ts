import type { Config } from "tailwindcss";

export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        obsidian: "#0F1215",
        slateSurface: "#1B2228",
        slateCard: "#232B32",
        ice: "#E6EDF3",
        mutedMeta: "#8D98A5",
        online: "#4ADE80",
        offline: "#6B7280",
      },
      fontFamily: {
        sans: ["Inter", "system-ui", "-apple-system", "Segoe UI", "Roboto", "sans-serif"],
      },
    },
  },
  plugins: [],
} satisfies Config;
