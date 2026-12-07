// Acciones del administrador que cambian la instalación y después releen el estado.
import { app } from './app.svelte'
import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'

// applyDraft aplica lo marcado (agentes, perfiles, proveedores) mostrando el registro; devuelve
// si salió bien (el aviso de cambios sin aplicar cierra la app solo en ese caso).
export async function applyDraft(): Promise<boolean> {
  return app.run(app.t('Aplicando cambios', 'Applying changes'), async () => {
    await ManagerService.Apply(app.request())
    await app.load()
  })
}

export async function reapply() {
  if (await app.run(app.t('Reaplicando la instalación', 'Reapplying the installation'), () => ManagerService.Reapply())) {
    await app.load(true)
  }
}

export async function verifyModels() {
  await app.run(app.t('Revisando modelos', 'Checking models'), () => ManagerService.VerifyModels())
}
