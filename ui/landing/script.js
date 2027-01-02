import { initSegments, reveal } from '../glass.js'
import { GARMENTS, drawGarment, el } from '../garments.js'
import { COLORS, GARMENT_NAME, PLACEMENT_NAME, VIEW_BOX, findColor, initWorkspace, renderLayout } from './workspace.js'

const $ = id => document.getElementById(id)

/** Kresby níž na stránce se vytvoří, až když se k nim uživatel blíží. */
const whenNear = (node, draw) => {
  const observer = new IntersectionObserver(
    ([entry]) => {
      if (!entry.isIntersecting) return
      observer.disconnect()
      draw()
    },
    { rootMargin: '700px 0px' },
  )
  observer.observe(node)
}

/* ---------- Dlaždice s funkcemi ---------- */

// Detail hrudi s mřížkou po 5 cm a kótou. Všechny rozměry jsou skutečné centimetry.
const drawCloseup = () => {
  const svg = $('closeup')
  const width = 28
  renderLayout(svg, { type: 'tshirt', color: '#1a1a1a', placement: 'front', widthCm: width })
  // Na úzké dlaždici bližší výřez na výšku, aby se vešla celá kóta.
  const narrow = matchMedia('(max-width: 640px)')
  const frame = () => svg.setAttribute('viewBox', narrow.matches ? '-20 8 40 44' : '-34 7.5 68 36')
  narrow.addEventListener('change', frame)
  frame()
  svg.setAttribute('preserveAspectRatio', 'xMidYMin slice')
  const [cx, cy] = GARMENTS.tshirt.anchors.front
  const height = (width * 120) / 280
  let grid = ''
  for (let at = -80; at <= 80; at += 5) grid += `M${at} -40V120M-80 ${at + 1}H80`
  el('path', { class: 'cu-grid', d: grid }, svg)
  el('rect', { class: 'cu-frame', x: cx - width / 2 - 0.6, y: cy - height / 2 - 0.6, width: width + 1.2, height: height + 1.2, rx: 0.6 }, svg)
  const y = cy + height / 2 + 2.7
  el('path', { class: 'cu-line', d: `M${cx - 14} ${y - 0.7}v1.4M${cx - 14} ${y}h28M${cx + 14} ${y - 0.7}v1.4` }, svg)
  el('rect', { class: 'cu-pill', x: cx - 3.2, y: y - 1.4, width: 6.4, height: 2.8, rx: 0.9 }, svg)
  el('text', { class: 'cu-text', x: cx, y: y + 0.52, 'text-anchor': 'middle' }, svg).textContent = `${width} cm`
}

// Čtyři místa pro potisk, vyznačená na skutečné kresbě.
const AREAS = { front: [['front', 22, 26], ['left-sleeve', 9, 9], ['right-sleeve', 9, 9]], back: [['back', 24, 30]] }

const drawAreas = () =>
  document.querySelectorAll('[data-areas]').forEach(svg => {
    const side = svg.dataset.areas
    svg.setAttribute('viewBox', VIEW_BOX)
    drawGarment(svg, { type: 'tshirt', color: '#1f2a44', side }).shade()
    for (const [place, width, height] of AREAS[side]) {
      const [x, y] = GARMENTS.tshirt.anchors[place]
      const top = height > 20 ? 13 : y - height / 2
      el('rect', { class: 'area-box', x: x - width / 2, y: top, width, height, rx: 1.4 }, svg)
    }
  })

const initTiles = () => {
  $('color-chips').innerHTML = COLORS.map(({ hex }) => `<span class="chip" style="--swatch:${hex}"></span>`).join('')
  whenNear($('closeup'), drawCloseup)
  whenNear(document.querySelector('.areas'), drawAreas)
}

/* ---------- Ukázky rozvržení ---------- */

const SAMPLES = [
  { type: 'hoodie', color: '#1f2a44', placement: 'back', widthCm: 26 },
  { type: 'tshirt', color: '#9a9ca1', placement: 'left-sleeve', widthCm: 9 },
  { type: 'hoodie', color: '#264d3a', placement: 'front', widthCm: 20, offsetYCm: 2 },
  { type: 'tshirt', color: '#1a1a1a', placement: 'back', widthCm: 32 },
]

const initGallery = () => {
  const list = $('gallery')
  SAMPLES.forEach((sample, i) => {
    const title = `${findColor(sample.color).name} ${GARMENT_NAME[sample.type]}`
    const detail = `${sample.widthCm} cm print on the ${PLACEMENT_NAME[sample.placement]}`
    const item = document.createElement('li')
    item.className = 'gallery-item'
    item.dataset.reveal = ''
    item.style.setProperty('--i', i)
    item.innerHTML = `<svg viewBox="${VIEW_BOX}" role="img" aria-label="${title}, ${detail}"></svg><p><strong>${title}</strong><span>${detail}</span></p>`
    list.appendChild(item)
    whenNear(item, () => renderLayout(item.querySelector('svg'), sample))
  })
}

/* ---------- Závěrečná výzva ---------- */

const initFinal = () => {
  const draw = (side, sample) => renderLayout(document.querySelector(`[data-final="${side}"]`), sample)
  whenNear(document.querySelector('.final-garments'), () => {
    draw('back', { type: 'hoodie', color: '#9a9ca1', placement: 'back', widthCm: 28 })
    draw('front', { type: 'tshirt', color: '#1f2a44', placement: 'front', widthCm: 28 })
  })
}

/* ---------- Menu na úzkých obrazovkách ---------- */

const initNav = () => {
  const toggle = $('nav-toggle')
  const nav = toggle.closest('.nav')
  const setOpen = isOpen => {
    nav.classList.toggle('is-open', isOpen)
    toggle.setAttribute('aria-expanded', String(isOpen))
    toggle.setAttribute('aria-label', isOpen ? 'Close menu' : 'Open menu')
  }
  toggle.addEventListener('click', () => setOpen(!nav.classList.contains('is-open')))
  $('nav-links').addEventListener('click', event => {
    if (event.target.closest('a')) setOpen(false)
  })
  document.addEventListener('pointerdown', event => {
    if (nav.classList.contains('is-open') && !nav.contains(event.target)) setOpen(false)
  })
  document.addEventListener('keydown', event => {
    if (event.key === 'Escape' && nav.classList.contains('is-open')) {
      setOpen(false)
      toggle.focus()
    }
  })
}

/* ---------- Navigace zvýrazní sekci, ve které právě jsi ---------- */

const initSpy = () => {
  const list = $('nav-links')
  const links = new Map([...list.querySelectorAll('a')].map(link => [link.hash.slice(1), link]))

  // Skleněná kapka leží pod odkazem, na který uživatel míří, jinak pod aktuální sekcí.
  const glide = document.createElement('li')
  glide.className = 'nav-glide'
  glide.setAttribute('role', 'presentation')
  list.prepend(glide)
  const glideTo = link => {
    const wasOn = glide.classList.contains('is-on')
    glide.classList.toggle('is-on', Boolean(link))
    if (!link) return
    // Když se kapka teprve objevuje, nemá odkud přijíždět.
    glide.classList.toggle('is-moving', wasOn)
    glide.style.setProperty('--x', `${link.parentElement.offsetLeft}px`)
    glide.style.setProperty('--w', `${link.offsetWidth}px`)
  }
  const rest = () => glideTo(list.querySelector('[aria-current]'))
  links.forEach(link => {
    link.addEventListener('pointerenter', () => glideTo(link))
    link.addEventListener('focus', () => glideTo(link))
    link.addEventListener('blur', rest)
  })
  list.addEventListener('pointerleave', rest)

  const observer = new IntersectionObserver(
    entries => {
      for (const entry of entries) {
        const link = links.get(entry.target.id)
        if (entry.isIntersecting) link.setAttribute('aria-current', 'true')
        else link.removeAttribute('aria-current')
      }
      if (!list.matches(':hover')) rest()
    },
    { rootMargin: '-45% 0px -50% 0px' },
  )
  links.forEach((_, id) => observer.observe($(id)))

  const nav = list.closest('.nav')
  const onScroll = () => nav.classList.toggle('is-scrolled', window.scrollY > 24)
  window.addEventListener('scroll', onScroll, { passive: true })
  onScroll()
}

initNav()
initWorkspace()
initTiles()
initGallery()
initFinal()
initSegments()
reveal()
initSpy()
