import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

process.chdir(join(import.meta.dir, '..'))
const out = 'target/site'
const api = '/api/rune_expressive/'
const project = 'https://github.com/shanthropic/rune-expressive'
const tagline = 'Material 3 Expressive components for Rune, written in Rust.'
const cargo = readFileSync('Cargo.toml', 'utf8').replaceAll('\r\n', '\n')
const { dependencies, package: pkg } = Bun.TOML.parse(cargo)
const { git, rev } = dependencies.rune
const manifest = `[package]
name = "hello-rune"
version = "0.1.0"
edition = "2024"

[dependencies]
rune-expressive = { path = "../rune-expressive" }
rune = { git = "${git}", rev = "${rev}" }

[patch.crates-io]
${cargo.split('[patch.crates-io]')[1].split('\n[')[0].trim()}`

const origin = process.env.SITE_ORIGIN ? new URL(process.env.SITE_ORIGIN).origin : ''
const icon = (name: string) => `<svg class="icon icon-${name}" aria-hidden="true"><use href="/assets/icons.svg#${name}"></use></svg>`
const previews: [string, string, string, string][] = [
  ['buttons', 'Button', 'button', '<span>Save</span>'],
  ['icon-buttons', 'IconButton', 'icon_button', `<span>${icon('heart')}</span>`],
  ['split-buttons', 'SplitButtonLayout', 'split_button', `<span>${icon('play')} Play</span><span>${icon('shuffle')}</span>`],
  ['button-groups', 'ButtonGroup', 'button_group', `<span>Day</span><span>${icon('check')}Week</span><span>Month</span>`],
  ['floating-action-buttons', 'MediumFloatingActionButton', 'fab', `<span>${icon('heart')}</span>`],
  ['extended-fabs', 'SmallExtendedFloatingActionButton', 'fab', `<span>${icon('play')}Play mix</span>`],
  ['fab-menu', 'FloatingActionButtonMenu', 'fab', `<span>${icon('heart')}</span><span>${icon('shuffle')}</span><span>${icon('close')}</span>`],
]
const sections = [
  ['/', 'Home', 'home'], ['/get-started/', 'Get started', 'start'],
  ['/components/', 'Components', 'components'], ['/foundations/', 'Foundations', 'foundations'],
  [api, 'API', 'api'], ['/playground/', 'Playground', 'play'],
]

function guide(slug: string, symbol: string, doc: string) {
  const url = `/${slug}/`
  const raw = `/${slug}.md`
  const markdown = readFileSync(`site/content${raw}`, 'utf8').replaceAll('\r\n', '\n')
    .replace('{{manifest}}', manifest).replace('{{revision}}', rev.slice(0, 7)).trim()
  const [heading, summary, ...body] = markdown.split('\n\n')
  const title = heading.slice(2)
  const anchors = markdown.split(/^## /m).slice(1).map(section => {
    const [label, ...text] = section.split('\n')
    return { label, id: label.toLowerCase().replace(/[^a-z0-9]+/g, '-'), terms: text.join(' ').trim() }
  })
  const reference = `${api}${doc}`
  if (!existsSync(`target/doc/rune_expressive/${doc}`)) throw Error(`Missing rustdoc for ${symbol}. Run cargo doc --lib --no-deps.`)
  const source = `${markdown}\n\n[${symbol} API](${reference}) · [Playground](/playground/)\n`
  return { url, raw, title, summary, body: body.join('\n\n'), anchors, reference, source, symbol }
}

const start = guide('get-started', 'rune_expressive', 'index.html')
const foundations = guide('foundations', 'MaterialExpressiveTheme', 'theme/struct.MaterialExpressiveTheme.html')
type Guide = ReturnType<typeof guide>
type Component = Guide & { key: string, preview: string }
const components: Component[] = previews.map(([key, symbol, module, preview]) => {
  return { ...guide(`components/${key}`, symbol, `components/${module}/struct.${symbol}.html`), key, preview }
})
const guides = [start, ...components, foundations]
const escape = Bun.escapeHTML
const search = [
  ...guides.map(g => ({ label: g.title, url: g.url, terms: g.symbol })),
  ...guides.flatMap(g => g.anchors.map(({ label, id, terms }) => ({
    label: `${g.title} / ${label}`, url: `${g.url}#${id}`, terms,
  }))),
  { label: 'Playground', url: '/playground/', terms: 'demo' },
  { label: 'Rust API', url: api, terms: 'rustdoc' },
]

function write(path: string, text: string) {
  const file = join(out, path)
  mkdirSync(dirname(file), { recursive: true })
  writeFileSync(file, text)
}

function page(url: string, title: string, description: string, main: string, raw?: string) {
  const links = sections.map(([href, label, name]) => {
    const active = url === href || (href === '/components/' && url.startsWith(href))
    const glyph = name === 'home' ? '<img src="/assets/mark.svg" width="26" height="26" alt="">' : icon(name)
    return `<a href="${href}" ${active ? `aria-current="${href === url ? 'page' : 'true'}"` : ''}><span>${glyph}</span>${label}</a>`
  }).join('')
  write(`${url}index.html`, `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>${escape(title)} · Rune Expressive</title>
  <meta name="description" content="${escape(description)}">
  ${origin ? `<link rel="canonical" href="${origin}${url}">` : ''}
  ${raw ? `<link rel="alternate" type="text/markdown" href="${raw}">` : ''}
  <link rel="icon" href="/assets/mark.svg" type="image/svg+xml">
  <link rel="stylesheet" href="/assets/site.css">
  <script>try{document.documentElement.dataset.theme=localStorage.getItem('theme')||''}catch{}</script>
  <script src="/assets/site.js" defer></script>
</head>
<body>
  <a class="skip" href="#content">Skip to content</a>
  <header>
    <details><summary aria-label="Menu">${icon('menu')}</summary><nav aria-label="Menu">${links}</nav></details>
    <a class="brand" href="/"><img src="/assets/mark.svg" width="30" height="30" alt="">Rune Expressive</a>
    <button id="search" aria-label="Search docs" aria-haspopup="dialog" title="Search docs (/)" hidden>${icon('search')}</button>
    <nav aria-label="Main">${links}</nav>
    <button id="theme" aria-label="Dark theme" title="Toggle theme" hidden>${icon('moon')}${icon('sun')}</button>
  </header>
  <main id="content" tabindex="-1">${main}</main>
  <footer>
    <span>Rune Expressive <small>v${pkg.version}</small></span>
    <a href="/llms.txt">llms.txt</a><a href="${project}">GitHub</a>
  </footer>
  <dialog aria-label="Search docs">
    <form method="dialog">${icon('search')}<input aria-label="Search docs" placeholder="Search docs" type="search" autofocus autocomplete="off"><button type="button" aria-label="Close search">${icon('close')}</button></form>
    <nav aria-label="Search results"></nav><p role="status" hidden>No matches</p>
  </dialog>
</body>
</html>\n`)
}

function artwork(g: Component) {
  return `<div class="preview ${g.key}" aria-hidden="true">${g.preview}</div>`
}

function tiles(descriptions = false) {
  return `<div class="tiles">${components.map(g => `<a href="${g.url}">${artwork(g)}
    <div><strong>${g.title}${icon('next')}</strong>${descriptions ? `<p>${g.summary}</p>` : ''}</div>
  </a>`).join('')}</div>`
}

function article(g: Guide | Component) {
  const anchors = g.anchors.map(({ label, id }) => `<a href="#${id}">${label}</a>`).join('')
  const body = Bun.markdown.html(g.body, { tables: true })
    .replace(/<h2>(.*?)<\/h2>/g, (_, label) => {
      const { id } = g.anchors.find(a => a.label === label)!
      return `<h2 id="${id}"><a href="#${id}">${label}</a></h2>`
    })
    .replace(/<pre><code class="language-(\w+)">([\s\S]*?)<\/code><\/pre>/g, (_, lang, code) => `
      <div class="snippet"><div><span>${lang === 'sh' ? 'Shell' : lang === 'toml' ? 'Cargo.toml' : 'Rust'}</span>
      <button class="copy" hidden>${icon('copy')}<span aria-live="polite">Copy</span></button></div>
      <pre><code>${code.trimEnd()}</code></pre></div>`)
  const component = 'preview' in g
  return `<div class="guide">
    <div class="intro">
      <div>${component ? '<a href="/components/">Components</a>' : ''}
        <h1>${g.title}</h1><p>${g.summary}</p>
        <div class="actions">
          ${component ? `<a class="pill" href="/playground/">${icon('play')}Playground</a>` : ''}
          <a href="${g.reference}">${icon('api')}API</a><a type="text/markdown" href="${g.raw}">${icon('file')}Markdown</a>
        </div>
      </div>${component ? `<a class="launch" href="/playground/">${artwork(g)}<span>${icon('play')}Playground</span></a>` : ''}
    </div>
    <div class="reading">
      <aside><strong>On this page</strong><nav aria-label="On this page">${anchors}</nav></aside>
      <article>${body}</article>
    </div>
  </div>`
}

if (!existsSync('demo/web/app_bg.wasm')) throw Error('Run bash demo/build-web.sh first.')
rmSync(out, { recursive: true, force: true })
cpSync('site/assets', `${out}/assets`, { recursive: true })
cpSync('target/doc', `${out}/api`, { recursive: true, filter: path => !path.endsWith('.lock') })
for (const file of ['app.js', 'app_bg.wasm', 'snippets', 'Inter-Regular.ttf', 'Inter-Medium.ttf', 'Inter-SemiBold.ttf']) {
  cpSync(`demo/web/${file}`, `${out}/playground/${file}`, { recursive: true })
}
write('playground/index.html', readFileSync('demo/web/index.html', 'utf8')
  .replace('<p>Rune &nbsp;/&nbsp; Material 3 Expressive</p>', '<p><a href="/components/" style="color:inherit">← Components</a></p>'))

page('/', 'Home', tagline, `
  <section class="hero">
    <div>
      <h1>Rune <span>Expressive</span></h1>
      <p>${tagline}</p>
      <div class="actions">
        <a class="pill" href="/get-started/">Get started ${icon('next')}</a>
        <a class="pill outline" href="/playground/">${icon('play')} Playground</a>
      </div>
    </div>
    <img src="/assets/expressive.svg" alt="" width="660" height="500">
  </section>
  <section class="collection"><h2><a href="/components/">Components ${icon('next')}</a></h2>${tiles()}</section>
  <section class="collection"><h2><a href="/foundations/">Foundations ${icon('next')}</a></h2>
    <div class="topics">${foundations.anchors.map(({ label, id }, i) => `<a href="/foundations/#${id}">${icon(['foundations','palette','type','components','motion','shuffle'][i])}${label}</a>`).join('')}</div>
  </section>`)

page('/components/', 'Components', 'Browse Rune Expressive components and Rust examples.',
  `<section class="catalog"><h1>Components</h1>${tiles(true)}</section>`)
for (const g of guides) {
  page(g.url, g.title, g.summary, article(g), g.raw)
  write(g.raw, g.source.replaceAll('](/', `](${origin}/`))
}
write('llms.txt', `# Rune Expressive\n\n> ${tagline} Crate ${pkg.version}, Rune ${rev}.\n\n${guides.map(g => `- [${g.title}](${origin}${g.raw}) ${g.summary}`).join('\n')}\n- [Rust API](${origin}${api})\n`)
write('search.json', JSON.stringify(search))
