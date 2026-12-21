import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import wails from "@wailsio/runtime/plugins/vite";

// https://vitejs.dev/config/
export default defineConfig({
  // go:embed solo puede incluir archivos dentro del paquete del Manager.
  build: {
    outDir: '../backend/dist',
    emptyOutDir: true,
  },
  server: {
    host: "127.0.0.1",
    port: Number(process.env.WAILS_VITE_PORT) || 9245,
    strictPort: true,
    // El logo vive en assets/ de la raíz del repo (Logo.svelte); el servidor de desarrollo
    // solo sirve archivos de las carpetas permitidas.
    fs: { allow: ['.', '../../assets'] },
  },
  plugins: [svelte(), wails("./bindings")],
});
