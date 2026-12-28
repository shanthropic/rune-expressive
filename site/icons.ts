import { readFileSync } from 'node:fs'

// Embed the same fixed paths in links and in Material's shadow roots. The
// app bar and actions can paint before any extra asset requests complete.
const sprite = readFileSync(new URL('./assets/icons.svg', import.meta.url), 'utf8')
const symbols = new Map(Array.from(sprite.matchAll(/<symbol id="([\w-]+)"[^>]*>(.*?)<\/symbol>/gs), match => [match[1], match[2]]))
export const mark = readFileSync(new URL('./assets/mark.svg', import.meta.url), 'utf8')
  .replace('<svg ', '<svg aria-hidden="true" width="32" height="32" ')

function pathsFor(name: string) {
  const paths = symbols.get(name)
  if (!paths) throw Error(`Unknown icon: ${name}`)
  return paths
}

export function icon(name: string) {
  return `<svg class="icon icon-${name}" viewBox="0 0 24 24" aria-hidden="true">${pathsFor(name)}</svg>`
}

export function glyph(name: string) {
  return Bun.escapeHTML(`<svg viewBox="0 0 24 24" aria-hidden="true"><g fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">${pathsFor(name)}</g></svg>`)
}
