// Acciones del administrador que cambian la instalación y después releen el estado.
import { app } from './app.svelte'
import { ManagerService } from '../../bindings/github.com/quiro90/unicorn/installer'
import type { Result } from '../../bindings/github.com/quiro90/unicorn/installer'

// applyDraft aplica lo marcado (agentes, perfiles, proveedores) mostrando el registro y los
// próximos pasos; devuelve si salió bien (el aviso de cambios sin aplicar cierra la app solo en
// ese caso).
export async function applyDraft(): Promise<boolean> {
  return app.run(app.t('Aplicando cambios', 'Applying changes'), async () => {
    keepNext(await ManagerService.Apply(app.request()))
    await app.load()
  })
}

export async function reapply() {
  if (await app.run(app.t('Reaplicando la instalación', 'Reapplying the installation'), async () => keepNext(await ManagerService.Reapply()))) {
    await app.load(true)
  }
}

// keepNext deja en la operación en curso lo que falta hacer en cada agente.
export function keepNext(result: Result | null) {
  if (app.op) app.op.next = result?.next ?? []
}

export async function verifyModels() {
  await app.run(app.t('Revisando modelos', 'Checking models'), () => ManagerService.VerifyModels())
}
