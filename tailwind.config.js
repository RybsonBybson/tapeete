import animate from "tailwindcss-animate";

/** @type {import('tailwindcss').Config} */
export default {
  darkMode: ["class"],
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    container: {
      center: true,
      padding: "2rem",
      screens: { "2xl": "1400px" },
    },
    extend: {
      colors: {
        base: "#0B0D12",
        surface: {
          DEFAULT: "#161922",
          2: "#1C202B",
          3: "#232836",
        },
        border: "#232836",
        cobalt: {
          DEFAULT: "#5B7CFA",
          hover: "#708CFF",
          press: "#4A6BE8",
          soft: "#1B2444",
        },
        emerald: {
          DEFAULT: "#10B981",
          hover: "#1FCB8F",
          soft: "#0E2B24",
        },
        coral: {
          DEFAULT: "#FF7A6B",
          hover: "#FF9184",
          soft: "#3A1D1A",
        },
        amber: {
          DEFAULT: "#F5A524",
          soft: "#33260F",
        },
        ink: {
          DEFAULT: "#F4F6FB",
          muted: "#9AA3B5",
          faint: "#687183",
        },
      },
      fontFamily: {
        sans: [
          "Inter",
          "Segoe UI Variable Text",
          "Segoe UI",
          "system-ui",
          "-apple-system",
          "sans-serif",
        ],
      },
      borderRadius: {
        "4xl": "2rem",
      },
      boxShadow: {
        card: "0 1px 0 0 rgba(255,255,255,0.03) inset, 0 18px 40px -24px rgba(0,0,0,0.8)",
        float: "0 24px 60px -20px rgba(0,0,0,0.75)",
      },
      keyframes: {
        "fade-in": {
          from: { opacity: "0" },
          to: { opacity: "1" },
        },
        "slide-in-right": {
          from: { transform: "translateX(100%)" },
          to: { transform: "translateX(0)" },
        },
        "slide-out-right": {
          from: { transform: "translateX(0)" },
          to: { transform: "translateX(100%)" },
        },
        "pop-in": {
          from: { opacity: "0", transform: "translate(-50%, -48%) scale(0.97)" },
          to: { opacity: "1", transform: "translate(-50%, -50%) scale(1)" },
        },
        "pop-out": {
          from: { opacity: "1", transform: "translate(-50%, -50%) scale(1)" },
          to: { opacity: "0", transform: "translate(-50%, -48%) scale(0.97)" },
        },
        "pulse-dot": {
          "0%, 100%": { opacity: "1" },
          "50%": { opacity: "0.35" },
        },
      },
      animation: {
        "fade-in": "fade-in 0.18s ease-out",
        "slide-in-right": "slide-in-right 0.24s cubic-bezier(0.32, 0.72, 0, 1)",
        "slide-out-right": "slide-out-right 0.2s cubic-bezier(0.32, 0.72, 0, 1)",
        "pop-in": "pop-in 0.18s ease-out",
        "pop-out": "pop-out 0.15s ease-in",
        "pulse-dot": "pulse-dot 1.8s ease-in-out infinite",
      },
    },
  },
  plugins: [animate],
};
