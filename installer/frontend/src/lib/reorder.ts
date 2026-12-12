// moveItem devuelve items con el de la posición from en el lugar del que está en to.
export function moveItem<T>(items: T[], from: number, to: number): T[] {
  const next = [...items]
  next.splice(to, 0, ...next.splice(from, 1))
  return next
}
