import { renderElement } from 'material/ssr'
import { catalog, extended, extendedGroups, foundations, groups, guides, tagline, type Component, type Guide } from './catalog'
import { icon } from './icons'
import type { Page } from './shell'
import { snippet } from './snippets'

// Material buttons have no href. Use the package's button stylesheet on
// anchors so links support native navigation, selection and new tabs.
function action(href: string, label: string, name: string, variant: 'filled' | 'tonal' | 'text', medium = false) {
  const classes = `mtrl-button mtrl-button--${variant}${medium ? ' mtrl-button--m' : ''}`
  return `<a href="${href}" class="${classes}">${name === 'next' ? label + icon(name) : icon(name) + label}</a>`
}

function artwork(g: Component) {
  return `<div class="artwork" aria-hidden="true"><div class="preview ${g.key}">${g.preview}</div></div>`
}

function tiles(items: Component[], descriptions = false) {
  const cards = items.map(g => {
    const summary = descriptions ? `<p>${Bun.escapeHTML(g.summary)}</p>` : ''
    const link = `<a href="${g.url}">${artwork(g)}<div class="caption"><h3>${g.title}${icon('next')}</h3>${summary}</div></a>`
    return renderElement('m-card', { variant: 'filled' }, link, { styles: 'link', cssBase: '/assets/shadow/' })
  })
  return `<div class="tiles">${cards.join('')}</div>`
}

const home: Page = {
  url: '/', title: 'Material 3 Expressive for Rune and Rust', description: tagline,
  content: `<section class="hero">
    <div>
      <h1>Rune <span>Expressive</span></h1>
      <p>${tagline}</p>
      <div class="actions">${action('/get-started/', 'Get started', 'next', 'filled', true)}${action('/playground/', 'Playground', 'play', 'tonal', true)}</div>
    </div>
    <img src="/assets/expressive.svg" alt="" width="740" height="500" fetchpriority="high">
  </section>
  <section class="collection">
    <div class="section-title"><h2>Components</h2><div class="actions">${action(extended.url, 'Extended', 'extended', 'text')}${action('/components/', `Material (${catalog.length})`, 'next', 'tonal')}</div></div>
    ${tiles(groups.map(group => group.items[0]))}
  </section>
  <section class="collection">
    <div class="section-title"><h2>Foundations</h2>${action('/foundations/', 'Read guide', 'next', 'tonal')}</div>
    <div class="topics">${foundations.anchors.map(({ label, id }, i) => `<a href="/foundations/#${id}">${icon(['foundations','palette','type','components','motion','shuffle'][i])}${label}</a>`).join('')}</div>
  </section>`,
}

function catalogHeader(current: string) {
  const links = [['/components/', 'Material', 'components'], [extended.url, 'Extended', 'extended']]
  return `<header class="catalog-header"><h1>Components</h1>
    <nav aria-label="Component catalog">${links.map(([url, label, name]) =>
      `<a class="mtrl-button mtrl-button--text" href="${url}"${current === url ? ' aria-current="page"' : ''}>${icon(name)}${label}</a>`).join('')}</nav>
  </header>`
}

function sections(collection: typeof groups) {
  return collection.map(group => `<section class="collection"><h2 id="${group.id}" tabindex="-1">${group.title}</h2>${tiles(group.items, true)}</section>`).join('')
}

function breadcrumb(g: Component) {
  const isExtended = g.url.startsWith(extended.url)
  const group = (isExtended ? extendedGroups : groups).find(group => group.items.includes(g))!
  const catalog = isExtended ? `<a href="${extended.url}">Extended</a>${icon('chevron')}` : ''
  return `<nav class="trail" aria-label="Breadcrumb"><a href="/components/">Components</a>${icon('chevron')}${catalog}<a href="${group.url}">${group.title}</a></nav>`
}

const collection: Page = {
  url: '/components/', title: 'Material components', description: 'Browse Rune Expressive components by purpose, with Rust examples and API references.',
  content: `<div class="catalog">
    ${catalogHeader('/components/')}
    <nav class="groups" data-sections aria-label="Component groups">${groups.map(group => `<a class="mtrl-button mtrl-button--text" href="#${group.id}">${group.shortTitle}</a>`).join('')}</nav>
    ${sections(groups)}
  </div>`,
}

function article(g: Guide | Component): Page {
  const anchors = g.anchors.map(({ label, id }) => `<a href="#${id}">${label}</a>`).join('')
  const body = Bun.markdown.html(g.body, { tables: true })
    // Wrap long Rust identifiers at word boundaries. Fenced examples keep
    // their source whitespace and scroll independently.
    .replace(/<code>([^<]*)<\/code>/g, (_, text: string) =>
      `<code>${text.replace(/::|_|[a-z](?=[A-Z])/g, '$&<wbr>')}</code>`)
    .replace(/<table>[\s\S]*?<\/table>/g, table =>
      `<div class="table-scroll" tabindex="0" role="region" aria-label="${Bun.escapeHTML(g.title)} table">${table}</div>`)
    .replace(/<h2>(.*?)<\/h2>/g, (_, label) => {
      const { id } = g.anchors.find(a => a.label === label)!
      return `<h2 id="${id}" tabindex="-1"><a href="#${id}">${label}</a></h2>`
    })
    .replace(/<pre><code class="language-(\w+)">([\s\S]*?)<\/code><\/pre>/g, (_, lang, code) => snippet(lang, code))
  if (g === extended) return {
    url: g.url, raw: g.raw, title: g.title, description: g.summary,
    content: `${catalogHeader(g.url)}
      <section class="extension-hero">
        <div><h2>${g.title}</h2>${Bun.markdown.html(g.intro)}
          <div class="actions">${action(g.reference, 'Rust API', 'api', 'tonal')}${action(g.raw, 'Markdown', 'file', 'text')}</div>
        </div>
        <img src="/assets/extended.svg" width="440" height="260" alt="">
      </section>
      <div class="catalog">${sections(extendedGroups)}</div>
      <article class="extension-setup">${body}</article>`,
  }
  const index = guides.indexOf(g)
  const neighbors = [guides[index - 1], guides[index + 1]].map((page, i) => page ?
    `<a rel="${i ? 'next' : 'prev'}" href="${page.url}"><small>${i ? 'Next' : 'Previous'} ${icon('next')}</small>${page.title}</a>` : '').join('')
  return {
    url: g.url, raw: g.raw, title: g.title, description: g.summary,
    content: `<div class="guide">
      <header class="intro">
        <div>${'preview' in g ? breadcrumb(g) : ''}
          <h1>${g.title}</h1>
          ${Bun.markdown.html(g.intro)}
          <div class="actions">${action('/playground/', 'Playground', 'play', 'filled')}${action(g.reference, 'Rust API', 'api', 'tonal')}${action(g.raw, 'Markdown', 'file', 'text')}</div>
        </div>${'preview' in g ? artwork(g) : ''}
      </header>
      <div class="reading">
        <aside><details><summary>On this page ${icon('chevron')}</summary><nav data-sections aria-label="On this page">${anchors}</nav></details></aside>
        <article>${body}<nav class="neighbors" aria-label="Guide navigation">${neighbors}</nav></article>
      </div>
    </div>`,
  }
}

function playground(build: string): Page {
  return {
    url: '/playground/', title: 'Component playground', description: 'Try Rune Expressive controls, motion and themes in the browser with WebGPU.',
    content: `<section class="playground">
      <h1>Component playground</h1>
      <p>Scroll to explore the controls. <span>Use <kbd>Tab</kbd>, the arrow keys and <kbd>Space</kbd> to interact.</span></p>
      <div id="frame"><div id="status" role="status">Loading Rune…</div><canvas aria-label="Interactive Rune components" id="rune-expressive-demo"></canvas></div>
      <noscript>Enable JavaScript and WebGPU to run the playground, or <a href="../components/">browse the component guides</a>.</noscript>
      <script type="module" src="./playground.js?v=${build}"></script>
    </section>`,
  }
}

export function pages(build: string) {
  return [home, collection, ...guides.map(article), playground(build)]
}
