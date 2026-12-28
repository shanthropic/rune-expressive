import { readFileSync } from 'node:fs'

// Static HTML needs the resolved values before Rune can run. Fail at build
// time when an upstream declaration changes instead of shipping stale defaults.
export function librarySource(path: string) {
  return readFileSync(new URL(`../src/${path}.rs`, import.meta.url), 'utf8')
}

export function sourceMatch(source: string, pattern: RegExp, label: string) {
  const match = source.match(pattern)
  if (!match) throw Error(`Missing ${label} for the static site adapter.`)
  return match
}

const palette = librarySource('color')
const expressive = sourceMatch(palette, /pub\s+fn\s+expressive_light\(\)\s*->\s*Self\s*\{([\s\S]*?)\.\.Self::light\(\)/, 'Expressive colors')[1]

function defaultColors(role: string) {
  const [, light, dark] = sourceMatch(palette, new RegExp(`\\b${role}:\\s*\\w+\\s*=\\s*\\(\\s*(\\w+),\\s*(\\w+)\\s*,?\\s*\\)`), role)
  const override = expressive.match(new RegExp(`\\b${role}:\\s*PaletteToken::(\\w+)\\s*\\.color\\(\\)`))?.[1]
  const hex = (token: string) => `#${sourceMatch(palette, new RegExp(`\\b${token}\\s*=\\s*0xFF([0-9A-Fa-f]{6})`), token)[1]}`
  return `light-dark(${hex(override || light)}, ${hex(dark)})`
}

// Resolve each role once. The Material elements and static Rune previews
// share CSS variables, including Material's higher-contrast replacements.
const roles = [
  'primary', 'on_primary', 'primary_container', 'on_primary_container',
  'secondary', 'on_secondary', 'secondary_container', 'on_secondary_container',
  'tertiary', 'on_tertiary', 'tertiary_container', 'on_tertiary_container',
  'surface', 'on_surface', 'on_surface_variant', 'surface_variant', 'surface_container',
  'surface_container_lowest', 'surface_container_low', 'surface_container_high',
  'surface_container_highest', 'outline', 'outline_variant',
  'inverse_surface', 'inverse_on_surface', 'inverse_primary', 'error', 'on_error',
]
const name = (role: string) => role.replaceAll('_', '-')

export function schemeColor(role: string) {
  if (!roles.includes(role)) throw Error(`Missing site color role: ${role}`)
  return `var(--mtrl-sys-color-${name(role)})`
}

export const themeStyles = `@media not (prefers-contrast: more) {
  :root[data-theme=expressive] {
    ${roles.map(role => `--mtrl-sys-color-${name(role)}: var(--rune-${name(role)}, ${defaultColors(role)});`).join('\n    ')}
  }
}
@media (prefers-contrast: more) {
  /* Keep Material's high-contrast surfaces and foregrounds. Tint its black
     or white text color slightly for the violet actions and selection. */
  :root[data-theme=expressive]:not([data-theme-contrast]) {
    --mtrl-sys-color-primary: color-mix(in srgb, var(--rune-primary) 20%, var(--mtrl-sys-color-on-surface));
    --mtrl-sys-color-primary-container: color-mix(in srgb, var(--rune-primary) 78%, var(--mtrl-sys-color-on-surface));
    --mtrl-sys-color-secondary-container: color-mix(in srgb, var(--rune-secondary) 80%, var(--mtrl-sys-color-on-surface));
  }
}`
