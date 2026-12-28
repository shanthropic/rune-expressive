import hljs from 'highlight.js/lib/core'
import bash from 'highlight.js/lib/languages/bash'
import ini from 'highlight.js/lib/languages/ini'
import rust from 'highlight.js/lib/languages/rust'
import { glyph, icon } from './icons'

hljs.registerLanguage('rust', rust)
hljs.registerLanguage('sh', bash)
hljs.registerLanguage('toml', ini)

// Bun's HTML renderer escapes fenced code. Decode one level for the build-time
// highlighter, which escapes the source again when emitting token spans.
export function snippet(language: string, escaped: string) {
  const source = escaped.trimEnd().replaceAll('&lt;', '<').replaceAll('&gt;', '>')
    .replaceAll('&quot;', '"').replaceAll('&amp;', '&')
  const code = hljs.highlight(source, { language }).value
  const label = language === 'sh' ? 'Shell' : language === 'toml' ? 'Cargo.toml' : 'Rust'
  return `<div class="snippet">
    <div class="tools">${icon('api')}<span>${label}</span>
      <m-icon-button class="wrap" toggle aria-label="Wrap lines" title="Wrap lines" icon="${glyph('wrap')}" hidden></m-icon-button>
      <m-button class="copy" variant="text" shape="square" icon="${glyph('copy')}" hidden><span aria-live="polite">Copy</span></m-button>
    </div>
    <pre tabindex="0" aria-label="${label} code"><code>${code}</code></pre>
  </div>`
}
