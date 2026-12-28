import 'material/styles/base-lite'
import 'material/themes/expressive'
import 'material/styles/button'
import 'material/elements/css/top-app-bar'
import 'material/elements/css/navigation-rail'
import 'material/elements/css/icon-button'
import 'material/elements/css/button'
import 'material/elements/css/card'
import { defineAppBar, defineButton, defineCard, defineIconButton, defineNavigationRail, type IconButtonElement } from 'material/elements'
import { setupSearch } from './search'
import { setupSections } from './sections'

defineButton()
defineIconButton()
defineCard()
defineAppBar()

function setupNavigation() {
  const compact = matchMedia('(max-width: 47rem)')
  const rail = document.querySelector('m-navigation-rail')!
  const menu = document.querySelector<IconButtonElement>('#menu')!
  function layout() {
    // Reset before changing layout so a wide, expanded rail never opens a
    // modal on resize. The modal supplies its own keyboard dismissal button.
    rail.removeAttribute('expanded')
    rail.setAttribute('layout', compact.matches ? 'modal' : 'standard')
    rail.toggleAttribute('no-toggle', !compact.matches)
    describe()
  }
  function describe() {
    const expanded = rail.hasAttribute('expanded')
    menu.setAttribute('aria-expanded', String(expanded))
    menu.setAttribute('aria-label', compact.matches ? 'Open navigation' : expanded ? 'Collapse navigation' : 'Expand navigation')
  }
  layout()
  defineNavigationRail()
  compact.addEventListener('change', layout)
  rail.addEventListener('expand', describe)
  rail.addEventListener('collapse', describe)
  menu.onclick = () => rail.toggle()
  menu.hidden = false
  document.querySelector('details.fallback')!.remove()
}

function setupTheme() {
  const button = document.querySelector<IconButtonElement>('#theme')!
  const root = document.documentElement
  const system = matchMedia('(prefers-color-scheme: dark)')
  function apply(dark: boolean) {
    const mode = dark ? 'dark' : 'light'
    if (root.dataset.themeMode !== mode) root.dataset.themeMode = mode
    if (button.selected !== dark) button.selected = dark
    button.title = dark ? 'Switch to light theme' : 'Switch to dark theme'
    return mode
  }
  apply(root.dataset.themeMode === 'dark')
  button.hidden = false
  let manual = false
  try { manual = ['dark', 'light'].includes(localStorage.getItem('theme') ?? '') } catch {}
  system.addEventListener('change', () => {
    if (!manual) apply(system.matches)
  })
  button.addEventListener('change', () => {
    manual = true
    const mode = apply(!!button.selected)
    try { localStorage.setItem('theme', mode) } catch {}
  })
}

// Only add a Tab stop when readers need to scroll horizontally.
const overflow = new ResizeObserver(entries => {
  for (const { target } of entries) {
    if (!(target instanceof HTMLElement)) continue
    const scrollable = target.scrollWidth > target.clientWidth
    target.tabIndex = scrollable ? 0 : -1
    const wrap = target.closest('.snippet')?.querySelector<IconButtonElement>('.wrap')
    if (wrap) wrap.hidden = !wrap.selected && !scrollable
  }
})
for (const element of document.querySelectorAll('.table-scroll, .snippet pre')) overflow.observe(element)

for (const block of document.querySelectorAll('.snippet')) {
  const wrap = block.querySelector<IconButtonElement>('.wrap')!
  const pre = block.querySelector('pre')!
  wrap.addEventListener('change', () => pre.classList.toggle('wrapped', wrap.selected))
  if (!navigator.clipboard) continue
  const button = block.querySelector<HTMLElement>('m-button.copy')!
  const code = pre.querySelector('code')!
  const label = button.querySelector('span')!
  let timer: number
  button.hidden = false
  button.onclick = async () => {
    try {
      await navigator.clipboard.writeText(code.textContent ?? '')
      label.textContent = 'Copied'
    } catch {
      const range = document.createRange()
      range.selectNodeContents(code)
      window.getSelection()?.removeAllRanges()
      window.getSelection()?.addRange(range)
      label.textContent = 'Code selected'
    }
    clearTimeout(timer)
    timer = window.setTimeout(() => { label.textContent = 'Copy' }, 2200)
  }
}

setupNavigation()
setupTheme()
setupSearch()
setupSections()
