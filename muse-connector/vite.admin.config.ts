import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { renameSync } from "node:fs";
import { fileURLToPath } from "node:url";

const outDir = fileURLToPath(new URL("./dist-admin", import.meta.url));

// muselink-server 的网页管理后台：产物由服务端挂在 /admin/ 下。
export default defineConfig(() => ({
  base: "/admin/",
  plugins: [
    react(),
    tailwindcss(),
    {
      name: "admin-index",
      closeBundle() {
        renameSync(`${outDir}/admin.html`, `${outDir}/index.html`);
      },
    },
  ],
  resolve: {
    alias: {
      "@": fileURLToPath(new URL("./src", import.meta.url)),
    },
  },
  build: {
    outDir,
    emptyOutDir: true,
    rollupOptions: { input: fileURLToPath(new URL("./admin.html", import.meta.url)) },
  },
  server: {
    port: 1430,
    proxy: { "/admin/api": "http://127.0.0.1:18790" },
  },
}));
