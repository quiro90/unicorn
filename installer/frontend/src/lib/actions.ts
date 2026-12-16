// Acciones del administrador que cambian la instalación y después releen el estado, y attempt,
// la forma común de llamar al servicio desde una vista.
import { app } from './app.svelte'
import { errorText } from './errors'
import type { Page } from './navigation'
import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
import type { Result } from '../../bindings/github.com/quiro90/unicorn/installer'

// attempt corre action; si falla, el error va al aviso en vez de cortar la vista. done es el
// aviso de éxito, si lo hay. Devuelve si salió bien.
export async function attempt(action: () => Promise<unknown>, done?: string): Promise<boolean> {
  try {
    await action()
    if (done) app.say(done)
    return true
  } catch (err) {
    app.say(errorText(err), true)
    return false
  }
}

// applyDraft aplica lo marcado (agentes, perfiles, proveedores) con el registro y los próximos
// pasos en la tarjeta de place; devuelve si salió bien (el aviso de cambios sin aplicar cierra
// la app solo en ese caso).
export async function applyDraft(place: Page): Promise<boolean> {
  return app.run(app.t('Aplicando cambios', 'Applying changes'), async () => {
    keepNext(await ManagerService.Apply(app.request()))
    await app.load()
  }, place)
}

// draftPage es la página con cambios sin aplicar: ahí se ve el progreso de Aplicar.
export function draftPage(): Page {
  return app.agentsDirty ? 'agents' : 'api'
}

export async function reapply() {
  if (await app.run(app.t('Reaplicando la instalación', 'Reapplying the installation'), async () => keepNext(await ManagerService.Reapply()), 'settings')) {
    await app.load(true)
  }
}

// keepNext deja en la operación en curso lo que falta hacer en cada agente.
export function keepNext(result: Result | null) {
  if (app.op) app.op.next = result?.next ?? []
}

export async function verifyModels() {
  await app.run(app.t('Revisando modelos', 'Checking models'), () => ManagerService.VerifyModels(), 'installed')
}
