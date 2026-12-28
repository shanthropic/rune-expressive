// Both the standalone demo and the docs host load the same versioned Rune build.
const canvas = document.querySelector('#rune-expressive-demo')
const status = document.querySelector('#status')
const version = new URL(import.meta.url).search

function unavailable(message) {
  status.textContent = message
  status.hidden = false
}

canvas.addEventListener('runepresent', () => { status.hidden = true }, { once: true })
canvas.addEventListener('runegpufallback', event => {
  event.preventDefault()
  unavailable(`Rune needs WebGPU to display this playground. ${event.detail.reason}`)
})
try {
  const { default: init, Playground } = await import(`./app.js${version}`)
  await init({ module_or_path: new URL(`./app_bg.wasm${version}`, import.meta.url) })
  // The standalone app follows Rune's system appearance. In the docs the
  // app bar can override it without remounting the canvas or losing input.
  const root = document.documentElement
  const dark = () => root.dataset.themeMode === 'dark'
  const app = new Playground(root.dataset.themeMode ? dark() : undefined)
  if (root.dataset.themeMode) {
    new MutationObserver(() => app.set_dark(dark())).observe(root, { attributeFilter: ['data-theme-mode'] })
  }
} catch (error) {
  unavailable('Could not load the playground. Reload the page to try again.')
  console.error(error)
}
