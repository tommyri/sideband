import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'
import { sideband } from './server/plugin.ts'

export default defineConfig({
  plugins: [react(), sideband()],
  assetsInclude: ['**/*.onnx'],
  worker: { format: 'es' },
  optimizeDeps: { exclude: ['onnxruntime-web'] },
  // Only this computer. The font comes from the desktop app.
  server: { host: '127.0.0.1', port: 5199, strictPort: true, fs: { allow: ['.', '../../apps/desktop/src/assets/fonts'] }, watch: { ignored: ['**/PROTOTYPE-wipe-me.json'] } },
})
