// Filtro en vivo de listas cortas (proyectos): sin mayúsculas ni tildes y «medio fuzzy». Cada
// palabra buscada tiene que estar en el texto, en cualquier orden; si no está tal cual, alcanza
// con que sus letras aparezcan en orden (`uncrn` encuentra `unicorn`).

export function matches(text: string, query: string): boolean {
  const haystack = normalize(text)
  return normalize(query).split(/\s+/).filter(Boolean).every((word) => haystack.includes(word) || isSubsequence(word, haystack))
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
