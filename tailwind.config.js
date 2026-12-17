/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        navy: {
          700: "#3730A3",
          800: "#1E293B",
          900: "#1E1B4B",
          950: "#0F172A",
        },
      },
    },
  },
  plugins: [],
};
