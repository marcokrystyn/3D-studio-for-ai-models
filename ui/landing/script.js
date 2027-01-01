import { initSegments, reveal } from '../glass.js'
import { GARMENT_NAME, PLACEMENT_NAME, findColor, initWorkspace, renderLayout } from './workspace.js'

const $ = id => document.getElementById(id)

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
    item.innerHTML = `<div class="backdrop gallery-stage"><svg role="img" aria-label="${title}, ${detail}"></svg></div><p><strong>${title}</strong><span>${detail}</span></p>`
    renderLayout(item.querySelector('svg'), sample)
    list.appendChild(item)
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
initGallery()
initSegments()
reveal()
initSpy()
