import { defineConfig } from "vite";
// Every window of the app is its own HTML entry (main, dock, selection overlay, drawing layer, camera card, effects layer).
export default defineConfig({
  server: { port: 5173, strictPort: true, watch: { ignored: ["**/src-tauri/**", "**/design/**"] } },
  clearScreen: false,
  build: { rollupOptions: { input: { main: "index.html", dock: "dock.html", overlay: "overlay.html", draw: "draw.html", cam: "cam.html", fx: "fx.html" } } },
});
