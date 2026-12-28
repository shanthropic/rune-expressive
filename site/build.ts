import { cpSync, existsSync, readFileSync, rmSync } from 'node:fs'
import { guides, llms, search } from './catalog'
import { pages } from './pages'
import { previewStyles } from './previews'
import { base, origin, out, publicURL, write, writeSitemap } from './publication'
import { documentHTML } from './shell'
import { themeStyles } from './tokens'

if (!existsSync('demo/web/theme.css')) throw Error('Run bash demo/build-web.sh first.')

async function browserAssets() {
  const bundle = await Bun.build({
    entrypoints: ['site/client/index.ts'], target: 'browser', minify: true,
    define: { 'process.env.NODE_ENV': '"production"' },
  })
  const script = await bundle.outputs.find(file => file.path.endsWith('.js'))!.text()
  const material = await bundle.outputs.find(file => file.path.endsWith('.css'))!.text()
  const styles = ['shell', 'content', 'guides', 'previews'].map(name => readFileSync(`site/styles/${name}.css`, 'utf8'))
  const palette = readFileSync('demo/web/theme.css', 'utf8')
  const css = [material, palette, themeStyles, ...styles, previewStyles].join('\n')
  write('assets/site.css', css)
  write('assets/site.js', script)
  return { css: `/assets/site.css?v=${Bun.hash(css).toString(36)}`, js: `/assets/site.js?v=${Bun.hash(script).toString(36)}` }
}

function staticAssets() {
  cpSync('site/assets', `${out}/assets`, { recursive: true })
  for (const file of ['hosts/card.css', 'ripple.css', 'card.css']) {
    cpSync(new URL(import.meta.resolve(`material/elements/css/${file}`)), `${out}/assets/shadow/${file}`)
  }
  for (const name of ['LICENSE', 'NOTICE']) {
    cpSync(`site/node_modules/material/${name}`, `${out}/assets/material-${name}.txt`)
  }
  cpSync('target/doc', `${out}/api`, { recursive: true, filter: path => !path.endsWith('.lock') })
  for (const file of [
    'playground.js', 'app.js', 'app_bg.wasm', 'snippets', 'Inter-Regular.ttf', 'Inter-Medium.ttf', 'Inter-SemiBold.ttf',
    'LICENSE', 'NOTICE', 'Inter-LICENSE.txt',
  ]) cpSync(`demo/web/${file}`, `${out}/playground/${file}`, { recursive: true })
}

rmSync(out, { recursive: true, force: true })
staticAssets()
const assets = await browserAssets()
const documents = pages(Bun.hash(readFileSync('demo/web/index.html')).toString(36))
for (const page of documents) write(`${page.url}index.html`, documentHTML(page, assets))
for (const guide of guides) write(guide.raw, guide.source.replaceAll('](/', `](${origin}${base}/`))
writeSitemap(documents.map(page => page.url))
write('llms.txt', llms(publicURL))
write('search.json', JSON.stringify(search.map(item => ({ ...item, url: `${base}${item.url}` }))))
write('.nojekyll', '')
