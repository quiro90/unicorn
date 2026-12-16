// Carga módulos de src que no usan el servicio ni la ventana (solo importan sus tipos).
import { after } from 'node:test'
import { createServer } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

export async function modules(...paths) {
  const server = await createServer({
    configFile: false,
    server: { middlewareMode: true, hmr: false, watch: null },
    plugins: [svelte({ compilerOptions: { dev: false } })],
  })
  after(() => server.close())
  return Promise.all(paths.map((path) => server.ssrLoadModule(path)))
}
