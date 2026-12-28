const theme = document.querySelector('.theme')
const system = matchMedia('(prefers-color-scheme: dark)')
const root = document.documentElement
const searchIndexURL = new URL('../search.json', document.currentScript.src)
function setTheme() {
  const dark = (root.dataset.theme || (system.matches ? 'dark' : 'light')) === 'dark'
  theme.setAttribute('aria-checked', String(dark))
}
setTheme()
theme.hidden = false
system.addEventListener('change', setTheme)
theme.onclick = () => {
  root.dataset.theme = theme.getAttribute('aria-checked') === 'true' ? 'light' : 'dark'
  try { localStorage.setItem('theme', root.dataset.theme) } catch {}
  setTheme()
}

const search = document.querySelector('#search')
search.hidden = false

// Wrapped labels, font changes and safe areas can all increase the bar height.
// Keep at least half the viewport free for reading and keyboard focus.
const header = document.querySelector('header')
const bar = document.querySelector('body > .bar')
function fitNavigation() {
  const bottom = Math.ceil(bar.getBoundingClientRect().height)
  const top = Math.ceil(header.getBoundingClientRect().height)
  const pin = bottom > 0 && (top + bottom) * 2 <= root.clientHeight
  if (pin) {
    root.style.setProperty('--header-inset', `${top}px`)
    root.style.setProperty('--bar-inset', `${bottom}px`)
  }
  root.classList.toggle('pinned', pin)
}
const navigationSize = new ResizeObserver(fitNavigation)
navigationSize.observe(header, { box: 'border-box' })
navigationSize.observe(bar, { box: 'border-box' })
window.addEventListener('resize', fitNavigation)
fitNavigation()

const dialog = document.querySelector('dialog')
const input = dialog.querySelector('input')
const results = dialog.querySelector('nav')
const status = dialog.querySelector('p')
let index
function updateResults() {
  if (!index) return
  const value = input.value.trim().toLowerCase()
  const matches = index.filter(({ label, terms }) => value
    ? `${label} ${terms}`.toLowerCase().includes(value)
    : !label.includes(' / '))
  results.replaceChildren(...matches.map(({ label, url }) => {
    const link = document.createElement('a')
    link.href = url
    link.textContent = label
    return link
  }))
  results.scrollTop = 0
  status.hidden = matches.length !== 0
  status.textContent = 'No matches'
}
search.onclick = async () => {
  input.value = ''
  dialog.showModal()
  input.focus()
  try {
    index ??= await (await fetch(searchIndexURL)).json()
    updateResults()
  } catch {
    status.textContent = 'Search unavailable. Try again.'
    status.hidden = false
  }
}
input.oninput = updateResults
input.form.onsubmit = event => {
  event.preventDefault()
  results.firstElementChild?.click()
}
dialog.addEventListener('click', event => {
  if (event.target.closest('a, button') || event.target === dialog) dialog.close()
})
dialog.addEventListener('keydown', event => {
  if (event.isComposing) return
  if (event.key === 'Escape') {
    event.preventDefault()
    dialog.close()
    return
  }
  if (!['ArrowUp', 'ArrowDown'].includes(event.key)) return
  event.preventDefault()
  const items = [input, ...results.children]
  const next = items.indexOf(event.target) + (event.key === 'ArrowUp' ? -1 : 1)
  items[(next + items.length) % items.length].focus()
})
document.addEventListener('keydown', event => {
  if (dialog.open) return
  if (event.key === '/' && !event.ctrlKey && !event.metaKey && !event.altKey) {
    event.preventDefault()
    search.click()
  }
})

for (const button of document.querySelectorAll('.copy')) {
  if (!navigator.clipboard) break
  button.hidden = false
  const label = button.querySelector('span')
  const code = button.closest('.snippet').querySelector('code')
  let timer
  button.onclick = async () => {
    try {
      await navigator.clipboard.writeText(code.textContent)
      label.textContent = 'Copied'
    } catch {
      const range = document.createRange()
      range.selectNodeContents(code)
      const selection = window.getSelection()
      selection.removeAllRanges()
      selection.addRange(range)
      label.textContent = 'Code selected'
    }
    clearTimeout(timer)
    timer = setTimeout(() => { label.textContent = 'Copy' }, 2200)
  }
}
