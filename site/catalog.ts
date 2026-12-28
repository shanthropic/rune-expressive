import { existsSync, readFileSync } from 'node:fs'
import { extendedPreviews, materialPreviews, type Preview } from './previews'

export const api = '/api/rune_expressive/'
export const project = 'https://github.com/shanthropic/rune-expressive'
export const tagline = 'Material 3 Expressive components for Rune, written in Rust.'
const cargo = Bun.TOML.parse(readFileSync('Cargo.toml', 'utf8')) as {
  package: { version: string }
  dependencies: { rune: { git: string, rev: string } }
}
export const version = cargo.package.version
const { git, rev } = cargo.dependencies.rune
const manifest = `[package]
name = "hello-rune"
version = "0.1.0"
edition = "2024"

[dependencies]
rune-expressive = { git = "${project}" }
rune = { git = "${git}", rev = "${rev}" }`

function guide(slug: string, symbol: string, doc: string) {
  if (!existsSync(`target/doc/rune_expressive/${doc}`)) throw Error(`Missing rustdoc for ${symbol}. Run cargo doc --lib --no-deps --features extended.`)
  const url = `/${slug}/`
  const raw = `/${slug}.md`
  const markdown = readFileSync(`site/content${raw}`, 'utf8').replaceAll('\r\n', '\n')
    .replace('{{manifest}}', manifest).replace('{{revision}}', rev.slice(0, 7)).trim()
  const [heading, intro, ...body] = markdown.split('\n\n')
  const title = heading.slice(2)
  const summary = intro.replace(/\[([^\]]+)\]\([^)]+\)/g, '$1').replace(/[`*]/g, '')
  const anchors = markdown.split(/^## /m).slice(1).map(section => {
    const [label, ...text] = section.split('\n')
    return { label, id: label.toLowerCase().replace(/[^a-z0-9]+/g, '-'), terms: text.join(' ').trim() }
  })
  const reference = `${api}${doc}`
  const source = `${markdown}\n\n[${symbol} API](${reference}) · [Playground](/playground/)\n`
  return { url, raw, title, summary, intro, body: body.join('\n\n'), anchors, reference, source, symbol }
}

export const start = guide('get-started', 'rune_expressive', 'index.html')
export const foundations = guide('foundations', 'MaterialExpressiveTheme', 'theme/struct.MaterialExpressiveTheme.html')
export const extended = guide('extended', 'rune_expressive::extended', 'extended/index.html')
export type Guide = ReturnType<typeof guide>
export type Component = Guide & { key: string, preview: string }

type Section = [id: string, title: string, keys: string[], shortTitle?: string]

function componentGroups(namespace: 'components' | 'extended', entries: Preview[], sections: Section[]) {
  const components = new Map<string, Component>()
  for (const [key, symbol, module, preview] of entries) {
    if (components.has(key)) throw Error(`Repeated component: ${key}`)
    const path = `${namespace}/${module}`
    const kind = existsSync(`target/doc/rune_expressive/${path}/type.${symbol}.html`) ? 'type' : 'struct'
    components.set(key, { ...guide(`${namespace}/${key}`, symbol, `${path}/${kind}.${symbol}.html`), key, preview })
  }
  const groups = sections.map(([id, title, keys, shortTitle = title]) => {
    const items = keys.map(key => {
      const item = components.get(key)
      if (!item) throw Error(`Unknown or repeated component: ${key}`)
      components.delete(key)
      return item
    })
    return { id, title, shortTitle, items, url: `/${namespace}/#${id}` }
  })
  if (components.size) throw Error(`Uncategorized components: ${[...components.keys()].join(', ')}`)
  return groups
}

export const groups = componentGroups('components', materialPreviews, [
  ['actions', 'Actions', ['buttons', 'icon-buttons', 'split-buttons', 'button-groups', 'floating-action-buttons', 'extended-fabs', 'fab-menu', 'floating-toolbars']],
  ['selection', 'Selection', ['chips', 'radio-buttons', 'switches', 'toggle-buttons']],
  ['input', 'Text and input', ['text-fields', 'search', 'scroll-field', 'time-pickers'], 'Input'],
  ['navigation', 'Navigation', ['app-bars', 'navigation-rail', 'navigation-bar']],
  ['containment', 'Content and overlays', ['lists', 'menus', 'bottom-sheets', 'dividers'], 'Content'],
  ['feedback', 'Feedback', ['loading-indicators', 'wavy-progress', 'pull-to-refresh']],
])
export const extendedGroups = componentGroups('extended', extendedPreviews, [
  ['data-visualization', 'Data visualization', ['column-charts', 'trend-charts', 'intensity-grids', 'capacity-indicators']],
])
export const catalog = groups.flatMap(group => group.items)
const extensions = extendedGroups.flatMap(group => group.items)
export const guides = [start, ...catalog, foundations, extended, ...extensions]

export const search = [
  ...guides.map(g => ({ label: g.title, url: g.url, terms: `${g.symbol} ${g.summary}` })),
  ...extendedGroups.map(group => ({ label: `Extended components / ${group.title}`, url: group.url, terms: group.items.map(item => item.title).join(' ') })),
  { label: 'Material components', url: '/components/', terms: 'catalog default' },
  { label: 'Playground', url: '/playground/', terms: 'demo' },
  { label: 'Rust API', url: api, terms: 'rustdoc' },
  ...guides.flatMap(g => g.anchors.map(({ label, id, terms }) => ({
    label: `${g.title} / ${label}`, url: `${g.url}#${id}`, terms,
  }))),
]

export function llms(publicURL: (path: string) => string) {
  return `# Rune Expressive\n\n> ${tagline} Crate ${version}, Rune ${rev}.\n\n${guides.map(g => `- [${g.title}](${publicURL(g.raw)}) ${g.summary}`).join('\n')}\n- [Rust API](${publicURL(api)})\n`
}
