import type { Config } from "tailwindcss";

export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        obsidian: "rgb(var(--mx-bg-rgb) / <alpha-value>)",
        slateSurface: "rgb(var(--mx-surface-rgb) / <alpha-value>)",
        slateCard: "rgb(var(--mx-card-rgb) / <alpha-value>)",
        ice: "rgb(var(--mx-text-rgb) / <alpha-value>)",
        mutedMeta: "rgb(var(--mx-muted-rgb) / <alpha-value>)",
        accent: "rgb(var(--mx-accent-rgb) / <alpha-value>)",
        accentInk: "rgb(var(--mx-accent-ink-rgb) / <alpha-value>)",
        online: "rgb(var(--mx-online-rgb) / <alpha-value>)",
        offline: "rgb(var(--mx-offline-rgb) / <alpha-value>)",
      },
      fontFamily: {
        sans: [
          "Inter",
          "system-ui",
          "-apple-system",
          "Segoe UI",
          "Roboto",
          "sans-serif",
        ],
      },
      borderRadius: {
        mx: "var(--mx-radius)",
        mxLg: "var(--mx-radius-lg)",
        mxSm: "var(--mx-radius-sm)",
      },
    },
  },
  plugins: [],
} satisfies Config;
