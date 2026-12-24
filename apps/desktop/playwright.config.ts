import { defineConfig } from "@playwright/test";

// Chrome paints a canvas on the GPU, then moves that canvas to its software painter
// once the page has read its pixels back a few times. The two painters differ on edges
// and shadows, so the same drawing gives other bytes for a reason outside our code.
// A test that compares bytes exactly carries this tag and runs with one painter from
// start to end; every other test keeps Chrome as a person has it.
const EXACT_PIXELS = /@exact-pixels/;

export default defineConfig({
  testDir: "./tests/companion",
  testMatch: "**/*.spec.ts",
  timeout: 30000,
  workers: 1,
  use: {
    browserName: "chromium",
    channel: "chrome",
    baseURL: "http://127.0.0.1:4173",
  },
  projects: [
    { name: "chrome", grepInvert: EXACT_PIXELS },
    {
      name: "chrome-software-canvas",
      grep: EXACT_PIXELS,
      use: { launchOptions: { args: ["--disable-accelerated-2d-canvas"] } },
    },
  ],
  webServer: {
    command: "npm run dev -- --port 4173 --strictPort",
    url: "http://127.0.0.1:4173/companion.html",
    reuseExistingServer: false,
  },
});
