import { mkdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

export const out = 'target/site'
export const origin = process.env.SITE_ORIGIN ? new URL(process.env.SITE_ORIGIN).origin : ''
if (origin && !/^https?:\/\//.test(origin)) throw Error('SITE_ORIGIN must be an HTTP or HTTPS origin.')

const basePath = (process.env.SITE_BASE_PATH || '').replace(/^\/+|\/+$/g, '')
if (basePath && !basePath.split('/').every(part => /^[\w-]+$/.test(part))) {
  throw Error('SITE_BASE_PATH must contain only slash-separated URL path segments.')
}
export const base = basePath ? `/${basePath}` : ''

function hostedURL(path: string, host: string) {
  if (!path.startsWith('/') || path.startsWith('//')) return path
  const prefixed = path.startsWith(base) && /^[/?#]|^$/.test(path.slice(base.length))
  return host + (prefixed ? path : base + path)
}

export function publicURL(path: string) {
  return hostedURL(path, origin)
}

// Match URL attributes on native and custom elements without touching examples,
// script text or escaped markup inside other attributes.
function hostedHTML(html: string) {
  return new HTMLRewriter().on('[href], [src], [action]', {
    element(element) {
      for (const name of ['href', 'src', 'action']) {
        const value = element.getAttribute(name)
        if (!value) continue
        const hosted = hostedURL(value, '')
        if (hosted !== value) element.setAttribute(name, hosted)
      }
    },
  }).transform(html)
}

export function write(path: string, text: string) {
  const file = join(out, path)
  mkdirSync(dirname(file), { recursive: true })
  writeFileSync(file, base && path.endsWith('.html') ? hostedHTML(text) : text)
}

const brand = 'Rune Expressive'
const escape = Bun.escapeHTML

export function metadata(url: string, title: string, description: string, raw?: string): string {
  const heading = escape(`${title} · ${brand}`)
  const summary = escape(description)
  const tags = [
    `<title>${heading}</title>`,
    `<meta name="description" content="${summary}">`,
    `<meta property="og:site_name" content="${brand}">`,
    `<meta property="og:type" content="${raw ? 'article' : 'website'}">`,
    `<meta property="og:title" content="${heading}">`,
    `<meta property="og:description" content="${summary}">`,
  ]
  if (raw) tags.push(`<link rel="alternate" type="text/markdown" href="${escape(publicURL(raw))}">`)
  if (origin) {
    const canonical = publicURL(url)
    const site = { '@type': 'WebSite', name: brand, url: publicURL('/') }
    const page = url === '/' ? site : {
      '@type': raw ? 'TechArticle' : url === '/components/' ? 'CollectionPage' : 'WebPage',
      name: title,
      url: canonical,
      isPartOf: site,
      encoding: raw ? { '@type': 'MediaObject', contentUrl: publicURL(raw), encodingFormat: 'text/markdown' } : undefined,
    }
    const data = JSON.stringify({ '@context': 'https://schema.org', ...page, description, inLanguage: 'en' })
    tags.push(
      `<link rel="canonical" href="${escape(canonical)}">`,
      `<meta property="og:url" content="${escape(canonical)}">`,
      `<script type="application/ld+json">${data.replaceAll('<', '\\u003c')}</script>`,
    )
  }
  return tags.join('\n  ')
}

export function writeSitemap(urls: string[]): void {
  if (!origin) return
  const pages = new Set(urls.map(publicURL))
  const entries = Array.from(pages, url => `  <url><loc>${escape(url)}</loc></url>`)
  write('sitemap.xml', `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${entries.join('\n')}
</urlset>\n`)
}
