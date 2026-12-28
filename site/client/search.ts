import 'material/elements/css/search'
import { defineSearch, type SearchElement } from 'material/elements'

type Entry = { label: string, url: string, terms: string }

function validEntry({ label, terms, url }: Entry) {
  return typeof label === 'string' && typeof terms === 'string' && typeof url === 'string'
    && url.startsWith('/') && new URL(url, location.href).origin === location.origin
}

function results(index: Entry[], value: string) {
  const query = value.trim().toLowerCase()
  if (!query) return index.filter(entry => !entry.url.includes('#'))

  const words = query.split(/\s+/)
  const matches = []
  for (const entry of index) {
    const label = entry.label.toLowerCase()
    const terms = entry.terms.toLowerCase()
    if (!words.every(word => label.includes(word) || terms.includes(word))) continue
    const section = label.split(' / ')[1]
    // A page name also prefixes all its sections. Show matching guides first
    // unless the reader asks for a section by name.
    const rank = label === query || terms === query ? 0
      : !section && label.startsWith(query) ? 1
      : !section && label.includes(query) ? 2
      : section === query ? 3
      : !section || section.includes(query) ? 4
      : label.includes(query) ? 5 : 6
    matches.push({ entry, rank })
  }
  return matches.sort((a, b) => a.rank - b.rank).map(match => match.entry)
}

function ownsShortcut(node: EventTarget) {
  return node instanceof HTMLElement && (node.isContentEditable || node.matches(
    'input, textarea, select, canvas, [role="textbox"], [role="searchbox"], [aria-modal="true"], :modal',
  ))
}

export function setupSearch() {
  // Material 3.23.15 uses role="none" on the docked search's internal
  // dialog. Axe flags this role; the public API only exposes the view mode.
  defineSearch()
  const host = document.querySelector<SearchElement>('#search')
  const trigger = document.getElementById('open-search')
  if (!host?.component || !trigger) return

  const search = host.component
  const compact = matchMedia('(max-width: 47rem)')
  const icon = trigger.getAttribute('icon') ?? undefined
  let index: Entry[] | undefined
  let loading = false
  let submitted = false

  // The built-in status announces result counts but is visually hidden.
  const message = (text: string) => {
    host.style.setProperty('--search-message', text ? JSON.stringify(text) : 'none')
    search.input.ariaDescription = text || null
  }

  function update() {
    if (!index) return
    const matches = results(index, search.getValue())
    message(matches.length ? '' : 'No matches. Try another search.')
    search.setSuggestions(matches.map(({ label, url }) => {
      const [guide, section] = label.split(' / ')
      return { text: section || guide, supportingText: section && guide, value: url, icon }
    }))
  }

  const visit = (url: string) => {
    host.value = ''
    host.close()
    location.assign(url)
  }

  async function load() {
    if (loading) return
    loading = true
    search.input.ariaBusy = 'true'
    search.removeTrailingItem('retry')
    message('Loading docs…')
    try {
      const response = await fetch(new URL('../search.json', import.meta.url))
      if (!response.ok) throw Error(response.statusText)
      const entries: Entry[] = await response.json()
      if (!entries.every(validEntry)) throw Error('Invalid search index')
      index = entries
    } catch {
      message('Search unavailable. Press Enter to retry.')
      search.addTrailingItem({
        id: 'retry', type: 'icon', ariaLabel: 'Retry search', content: '↻',
        onClick: () => { search.focus(); void load() },
      })
    } finally {
      loading = false
      search.input.ariaBusy = 'false'
    }
    update()
    if (submitted && index) submit()
    submitted = false
  }

  function submit() {
    if (loading) submitted = true
    else if (!index) void load()
    else {
      const first = search.getSuggestions()[0]
      if (first?.value) visit(first.value)
    }
  }

  search.on('open', () => index ? update() : void load())
  search.on('input', () => {
    submitted = false
    update()
  })
  search.on('select', ({ value }) => visit(value))
  search.on('change', submit)
  search.on('close', () => {
    submitted = false
    if (compact.matches) trigger.focus({ preventScroll: true })
  })
  search.input.autocomplete = 'off'
  search.input.enterKeyHint = 'search'
  search.input.addEventListener('keydown', event => {
    if (event.isComposing) event.stopPropagation()
    // The component only submits nonempty queries. Leave arrow selections to it.
    else if (event.key === 'Enter' && host.open && !search.getValue() && !search.input.hasAttribute('aria-activedescendant')) submit()
  }, true)

  const layout = () => { host.viewMode = compact.matches ? 'fullscreen' : 'docked' }
  layout()
  compact.addEventListener('change', layout)
  const open = () => {
    host.open = true
    host.focus()
  }
  trigger.addEventListener('click', open)
  document.addEventListener('keydown', event => {
    if (event.key !== '/' || event.defaultPrevented || event.isComposing || event.ctrlKey || event.metaKey || event.altKey) return
    if (host.open || document.querySelector(':modal') || event.composedPath().some(ownsShortcut)) return
    event.preventDefault()
    open()
  })
  host.hidden = trigger.hidden = false
}
