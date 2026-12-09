// Filtro en vivo de listas cortas (proyectos): sin mayúsculas ni tildes y «medio fuzzy». Cada
// palabra buscada tiene que estar en el texto, en cualquier orden; si no está tal cual, alcanza
// con que sus letras aparezcan en orden (`uncrn` encuentra `unicorn`).

export function matches(text: string, query: string): boolean {
  return rank(text, query) !== null
}

// rank dice cómo coincide: 0 si cada palabra está tal cual, 1 si alguna solo por letras en orden,
// null si no coincide. Sirve para mostrar primero lo exacto sin dejar afuera lo aproximado.
export function rank(text: string, query: string): 0 | 1 | null {
  const haystack = normalize(text)
  let level: 0 | 1 = 0
  for (const word of normalize(query).split(/\s+/).filter(Boolean)) {
    if (haystack.includes(word)) continue
    if (!isSubsequence(word, haystack)) return null
    level = 1
  }
  return level
}

// las rutas de Windows y de Unix se buscan igual
function normalize(value: string): string {
  return value.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase().replaceAll('\\', '/')
}

function isSubsequence(word: string, text: string): boolean {
  let at = 0
  for (const char of word) {
    at = text.indexOf(char, at) + 1
    if (at === 0) return false
  }
  return true
}
