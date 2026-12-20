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
        /* Palette sampled straight from the hand-drawn logo (images/tapeete.png). */
        base: "#0F1013",
        surface: {
          DEFAULT: "#17181D",
          2: "#1E2026",
          3: "#272A31",
        },
        sunken: "#131418",
        border: "#2A2C34",
        "border-strong": "#3A3D47",
        cobalt: {
          DEFAULT: "#4276C4",
          hover: "#5589DB",
          press: "#3564AC",
          soft: "#1B2A44",
          light: "#A9C6F2",
        },
        emerald: {
          DEFAULT: "#289443",
          hover: "#33A852",
          press: "#1F7A36",
          soft: "#112F1D",
          light: "#8ADCA6",
        },
        coral: {
          DEFAULT: "#B5348E",
          hover: "#CB4BA5",
          press: "#982A77",
          soft: "#34182B",
          light: "#F0A3D8",
        },
        amber: {
          DEFAULT: "#C45C43",
          hover: "#D76E54",
          press: "#A94B36",
          soft: "#371F19",
          light: "#F3A58E",
        },
        ink: {
          DEFAULT: "#F4F2EE",
          muted: "#A7A5AD",
          faint: "#75737C",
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
        display: ["Segoe Print", "Segoe Script", "Bradley Hand", "cursive"],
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
