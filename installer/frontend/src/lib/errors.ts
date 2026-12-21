// errorText es el texto de un error de Go, de JS o de lo que sea que llegue a un catch.
export function errorText(err: unknown): string {
  if (err instanceof Error) return err.message
  if (typeof err === 'object' && err && 'message' in err) return String((err as { message: unknown }).message)
  return String(err)
}
