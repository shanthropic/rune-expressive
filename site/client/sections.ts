// Keep real fragment links for no-script navigation, history and sharing.
// Mark the heading at the reading edge, including after a rail resize.
export function setupSections() {
  const nav = document.querySelector<HTMLElement>('[data-sections]')
  if (!nav) return
  const links = Array.from(nav.querySelectorAll('a'))
  const headings = links.map(link => document.getElementById(link.hash.slice(1))!)
  const details = nav.closest('details')
  const aside = nav.closest('aside')
  const context = document.querySelector<HTMLElement>('.context')
  const title = document.querySelector('main h1')!
  const bar = document.querySelector('m-app-bar')!
  let inline: boolean
  let active: HTMLAnchorElement | undefined
  let pending = false

  function update() {
    pending = false
    const root = document.documentElement
    const pastTitle = title.getBoundingClientRect().bottom <= bar.getBoundingClientRect().bottom
    const edge = parseFloat(getComputedStyle(root).scrollPaddingTop) + parseFloat(getComputedStyle(headings[0]).scrollMarginTop) + 4
    let index = headings.findLastIndex(heading => heading.getBoundingClientRect().top <= edge)
    if (window.scrollY > 0 && window.scrollY + innerHeight >= root.scrollHeight - 1) {
      // Several short sections may share the last scroll position.
      const target = headings.findIndex(heading => heading.matches(':target') && heading.getBoundingClientRect().top >= edge - 6)
      index = target === -1 ? headings.length - 1 : target
    }
    const current = links[Math.max(0, index)]
    if (context && context.hidden === pastTitle) context.hidden = !pastTitle
    if (active === current) return
    active?.removeAttribute('aria-current')
    current.setAttribute('aria-current', 'location')
    active = current
  }

  function schedule() {
    if (!pending) requestAnimationFrame(update)
    pending = true
  }

  if (details && aside) {
    nav.addEventListener('click', event => {
      if (inline && event.target instanceof HTMLAnchorElement && !event.ctrlKey && !event.metaKey && !event.shiftKey) details.open = false
    })
    new ResizeObserver(() => {
      const compact = getComputedStyle(aside).position === 'static'
      if (compact !== inline) details.open = !compact
      inline = compact
    }).observe(aside)
  }
  new ResizeObserver(schedule).observe(document.querySelector('main')!)
  window.addEventListener('scroll', schedule, { passive: true })
  window.addEventListener('hashchange', schedule)
  window.addEventListener('resize', schedule)
}
