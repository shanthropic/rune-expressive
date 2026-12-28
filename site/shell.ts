import { renderElement } from 'material/ssr'
import { api, project, version } from './catalog'
import { glyph, icon, mark } from './icons'
import { metadata, origin } from './publication'

const destinations = [
  ['home', 'Home', '/'],
  ['start', 'Get started', '/get-started/'],
  ['components', 'Components', '/components/'],
  ['foundations', 'Foundations', '/foundations/'],
  ['play', 'Playground', '/playground/'],
  ['api', 'Rust API', api],
]

function navigation(url: string) {
  const section = url.startsWith('/components/') || url.startsWith('/extended/') ? '/components/' : url
  const current = destinations.find(([, , href]) => section === href)?.[0]
  const items = destinations.map(([id, label, href]) =>
    `<m-navigation-rail-item value="${id}" href="${href}" icon="${glyph(id)}">${label}</m-navigation-rail-item>`)
  const rail = renderElement('m-navigation-rail', {
    id: 'primary', value: current, 'no-toggle': true, 'expanded-width': 240, 'indicator-width': 'full-width',
  }, items.join(''))

  // The modal rail requires script. Keep ordinary, crawlable destinations
  // available on compact screens and in browsers without declarative roots.
  const links = destinations.map(([id, label, href]) =>
    `<a href="${href}"${id === current ? ` aria-current="${url === href ? 'page' : 'true'}"` : ''}>${label}</a>`)
  return `${rail}<details class="fallback"><summary>Menu</summary><nav aria-label="Main">${links.join('')}</nav></details>`
}

function appBar(guide?: string) {
  // Keep titles in the document so they can wrap and fragment offsets stay
  // stable when the user scrolls a guide or expands the rail.
  return renderElement('m-app-bar', { type: 'small' }, `
    <a class="skip" slot="leading" href="#content">Skip to content</a>
    <m-icon-button id="menu" slot="leading" aria-label="Expand navigation" aria-controls="primary" icon="${glyph('menu')}" hidden></m-icon-button>
    <a class="brand" slot="leading" href="/" aria-label="Rune Expressive home">${mark}<span>Rune Expressive</span></a>
    ${guide ? `<a class="context" slot="leading" href="#content" hidden>${icon('chevron')}<span>${Bun.escapeHTML(guide)}</span></a>` : ''}
    <m-search id="search" slot="trailing" placeholder="Search docs" aria-label="Search docs" aria-keyshortcuts="/" min-width="0px" hidden></m-search>
    <m-icon-button id="open-search" slot="trailing" aria-label="Search docs" aria-haspopup="dialog" icon="${glyph('search')}" hidden></m-icon-button>
    <m-icon-button id="theme" slot="trailing" aria-label="Dark theme" toggle variant="standard" icon="${glyph('moon')}" selected-icon="${glyph('sun')}" hidden></m-icon-button>
    <a class="repository mtrl-button mtrl-button--text" slot="trailing" href="${project}">GitHub${icon('external')}</a>`)
}

export interface Page {
  url: string
  title: string
  description: string
  raw?: string
  content: string
}

export function documentHTML(page: Page, assets: { css: string, js: string }) {
  const { url, title, description, raw, content } = page
  return `<!doctype html>
<html lang="en" data-theme="expressive">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  ${metadata(url, title, description, raw)}
  ${origin ? '<link rel="sitemap" type="application/xml" href="/sitemap.xml">' : ''}
  <link rel="icon" href="/assets/mark.svg" type="image/svg+xml">
  <script>{let mode;try{mode=localStorage.getItem('theme')}catch{}document.documentElement.dataset.themeMode=mode==='dark'||mode==='light'?mode:matchMedia('(prefers-color-scheme: dark)').matches?'dark':'light'}</script>
  <link rel="stylesheet" href="${assets.css}">
  <script src="${assets.js}" type="module"></script>
</head>
<body>
  ${appBar(raw ? title : undefined)}
  <div class="layout">
    ${navigation(url)}
    <div class="page">
      <main id="content" tabindex="-1">${content}</main>
      <footer>
        <span>Rune Expressive · v${version}</span>
        <a href="/llms.txt">llms.txt</a><a href="${project}">GitHub</a><a href="#content">Back to top ${icon('up')}</a>
      </footer>
    </div>
  </div>
</body>
</html>\n`
}
