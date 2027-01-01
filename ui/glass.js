// Společný pohyb Liquid Glass: odlesk za kurzorem, zvlnění po stisku, klouzavé indikátory
// přepínačů, odhalení při posunu a paralaxa světel v pozadí.
// Při prefers-reduced-motion zůstanou jen okamžité změny bez animace.

const reduced = matchMedia('(prefers-reduced-motion: reduce)')
document.documentElement.classList.add('js')

// Odlesk na skle sleduje kurzor. Na dotykových zařízeních se nepoužije.
let lit = null
let frame = 0
document.addEventListener('pointermove', event => {
  if (event.pointerType !== 'mouse') return
  const glass = event.target.closest?.('.glass')
  if (lit && lit !== glass) lit.classList.remove('is-lit')
  lit = glass
  if (!glass) return
  cancelAnimationFrame(frame)
  frame = requestAnimationFrame(() => {
    const box = glass.getBoundingClientRect()
    glass.style.setProperty('--mx', `${event.clientX - box.left}px`)
    glass.style.setProperty('--my', `${event.clientY - box.top}px`)
    glass.classList.add('is-lit')
  })
})
document.documentElement.addEventListener('pointerleave', () => lit?.classList.remove('is-lit'))

// Zvlnění z místa stisku potvrzuje, že tlačítko stisk přijalo.
document.addEventListener('pointerdown', event => {
  if (reduced.matches) return
  const button = event.target.closest?.('.btn, [data-ripple]')
  if (!button || button.disabled || button.getAttribute('aria-disabled') === 'true') return
  const box = button.getBoundingClientRect()
  const ripple = document.createElement('span')
  ripple.className = 'ripple'
  ripple.style.left = `${event.clientX - box.left}px`
  ripple.style.top = `${event.clientY - box.top}px`
  ripple.style.setProperty('--ripple-scale', String(Math.ceil((Math.hypot(box.width, box.height) * 2) / 16)))
  button.appendChild(ripple)
  ripple.addEventListener('animationend', () => ripple.remove(), { once: true })
})

/* ---------- Přepínače: indikátor doklouže pod vybranou volbu ---------- */

const segments = new Set()

const place = seg => {
  const active =
    seg.querySelector('input:checked')?.closest('label') ?? seg.querySelector(':scope > [aria-selected="true"]')
  const indicator = seg.querySelector(':scope > .seg-indicator')
  if (!active) {
    indicator.style.opacity = '0'
    return
  }
  indicator.style.opacity = '1'
  seg.style.setProperty('--x', `${active.offsetLeft}px`)
  seg.style.setProperty('--y', `${active.offsetTop}px`)
  seg.style.setProperty('--w', `${active.offsetWidth}px`)
  seg.style.setProperty('--h', `${active.offsetHeight}px`)
}

const resize = new ResizeObserver(entries => {
  for (const entry of entries) {
    const seg = entry.target.closest('[data-seg]')
    if (seg) place(seg)
  }
})

/** Připraví všechny přepínače s atributem data-seg (volá se i opakovaně). */
export const initSegments = (root = document) => {
  root.querySelectorAll('[data-seg]').forEach(seg => {
    if (!segments.has(seg)) {
      segments.add(seg)
      const indicator = document.createElement('span')
      indicator.className = 'seg-indicator'
      indicator.setAttribute('aria-hidden', 'true')
      seg.prepend(indicator)
      seg.addEventListener('change', () => place(seg))
      seg.addEventListener('click', () => requestAnimationFrame(() => place(seg)))
      resize.observe(seg)
      for (const child of seg.children) resize.observe(child)
      place(seg)
      // Animace až po prvním umístění, aby indikátor při načtení nepřijížděl odnikud.
      requestAnimationFrame(() => seg.classList.add('is-ready'))
    } else {
      place(seg)
    }
  })
}

/** Po změně výběru z kódu (ne kliknutím) přepočítá polohu indikátorů. */
export const syncSegments = () => segments.forEach(place)

document.fonts?.ready.then(syncSegments)

/* ---------- Odhalení sekcí při posunu ---------- */

export const reveal = () => {
  const items = document.querySelectorAll('[data-reveal]:not(.is-in)')
  if (reduced.matches || !('IntersectionObserver' in window)) {
    items.forEach(item => item.classList.add('is-in'))
    return
  }
  const observer = new IntersectionObserver(
    entries => {
      for (const entry of entries) {
        if (!entry.isIntersecting) continue
        entry.target.classList.add('is-in')
        observer.unobserve(entry.target)
      }
    },
    { rootMargin: '0px 0px -8% 0px', threshold: 0.12 },
  )
  items.forEach(item => observer.observe(item))
}

/* ---------- Paralaxa světel: pozadí se posouvá pomaleji než obsah ---------- */

const blobs = [...document.querySelectorAll('.blob')]
let ticking = false
const parallax = () => {
  ticking = false
  if (reduced.matches) return
  const y = window.scrollY
  blobs.forEach((blob, i) => blob.style.setProperty('--parallax', `${(-y * (0.05 + i * 0.03)).toFixed(1)}px`))
}
if (blobs.length) {
  window.addEventListener(
    'scroll',
    () => {
      if (ticking) return
      ticking = true
      requestAnimationFrame(parallax)
    },
    { passive: true },
  )
  reduced.addEventListener('change', () => blobs.forEach(blob => blob.style.removeProperty('--parallax')))
}

initSegments()
reveal()
