// Acciones del administrador que cambian la instalación y después releen el estado.
import { app, errorText } from './app.svelte'
import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'

async function quick(call: () => Promise<unknown>, done: string) {
  try {
    await call()
    await app.load(true)
    app.say(done)
  } catch (err) {
    app.say(errorText(err), true)
  }
}

export const setPath = (on: boolean) =>
  quick(() => ManagerService.SetPath(on), on ? app.t('Agregado al PATH: abrí una terminal nueva', 'Added to PATH: open a new terminal') : app.t('Quitado del PATH', 'Removed from PATH'))

export const setShortcut = (on: boolean) =>
  quick(() => ManagerService.SetShortcut(on), on ? app.t('Acceso directo creado', 'Shortcut created') : app.t('Acceso directo quitado', 'Shortcut removed'))

// applyDraft aplica lo marcado (agentes, perfiles, proveedores) mostrando el registro.
export async function applyDraft() {
  if (await app.run(app.t('Aplicando cambios', 'Applying changes'), () => ManagerService.Apply(app.request()))) {
    await app.load()
  }
}

export async function reapply() {
  if (await app.run(app.t('Reaplicando la instalación', 'Reapplying the installation'), () => ManagerService.Reapply())) {
    await app.load()
  }
}

export async function verifyModels() {
  await app.run(app.t('Revisando modelos', 'Checking models'), () => ManagerService.VerifyModels())
}
