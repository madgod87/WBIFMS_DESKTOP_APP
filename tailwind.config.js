/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        navy: {
          800: "#163858",
          900: "#0F2A44",
          950: "#091B2C",
        },
      },
    },
  },
  plugins: [],
};
