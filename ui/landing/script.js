import { initSegments, reveal } from '../glass.js'
import { VIEW, drawGarment, placePrint, recolor } from '../garments.js'

const $ = id => document.getElementById(id)

// Stejné barvy jako ve studiu.
const COLORS = [
  { name: 'Black', hex: '#1a1a1a' },
  { name: 'White', hex: '#f4f4f2' },
  { name: 'Heather gray', hex: '#9a9ca1' },
  { name: 'Navy', hex: '#1f2a44' },
  { name: 'Bottle green', hex: '#264d3a' },
  { name: 'Brick', hex: '#a8432f' },
]
const GARMENT_NAME = { tshirt: 'T-shirt', hoodie: 'Hoodie' }
const PLACEMENT_NAME = { front: 'front', back: 'back', 'left-sleeve': 'left sleeve', 'right-sleeve': 'right sleeve' }
const colorName = hex => COLORS.find(c => c.hex === hex).name

// Ukázkový potisk z kontraktu (280 × 120).
const PRINT = { href: new URL('../../contract/examples/print.svg', import.meta.url).href, aspect: 120 / 280 }

const render = (svg, { type, color, placement, widthCm, offsetYCm = 0 }) => {
  svg.replaceChildren()
  svg.setAttribute('viewBox', `${VIEW.x} ${VIEW.y} ${VIEW.w} ${VIEW.h}`)
  const garment = drawGarment(svg, { type, color, side: placement === 'back' ? 'back' : 'front' })
  placePrint(svg, { type, placement, widthCm, offsetYCm, ...PRINT })
  garment.shade()
}

/* ---------- Živá ukázka v hero ---------- */

const hero = { type: 'tshirt', color: COLORS[0].hex, placement: 'front', widthCm: 26 }

// Na mikině zepředu začíná potisk až pod šňůrkami.
const offsetY = ({ type, placement }) => (type === 'hoodie' && placement === 'front' ? 2 : 0)

const drawHero = () => {
  render($('hero-garment'), { ...hero, offsetYCm: offsetY(hero) })
  describeHero()
}

const describeHero = () => {
  $('hero-garment-label').textContent =
    `${GARMENT_NAME[hero.type]} in ${colorName(hero.color).toLowerCase()}, ${hero.widthCm} cm print on the ${PLACEMENT_NAME[hero.placement]}`
}

const initHero = () => {
  const box = $('hero-swatches')
  COLORS.forEach(({ name, hex }, i) => {
    const label = document.createElement('label')
    label.className = 'hero-swatch'
    label.title = name
    label.innerHTML = `<input type="radio" name="hero-color" value="${hex}"${i === 0 ? ' checked' : ''}><span style="--swatch:${hex}"></span><span class="visually-hidden">${name}</span>`
    box.appendChild(label)
  })
  box.addEventListener('change', event => {
    hero.color = event.target.value
    // Barva se přelije (přechod v CSS), obrys zůstává.
    recolor($('hero-garment'), hero.color)
    describeHero()
  })

  const swap = (name, key) =>
    document.querySelectorAll(`input[name="${name}"]`).forEach(input =>
      input.addEventListener('change', () => {
        hero[key] = input.value
        const svg = $('hero-garment')
        svg.classList.remove('is-swapping')
        // Vynutí nové spuštění animace výměny.
        void svg.getBoundingClientRect()
        drawHero()
        svg.classList.add('is-swapping')
      }),
    )
  swap('hero-garment', 'type')
  swap('hero-area', 'placement')

  const range = $('hero-width')
  const showWidth = () => {
    hero.widthCm = Number(range.value)
    $('hero-width-value').textContent = `${hero.widthCm} cm`
    range.style.setProperty('--fill', `${((hero.widthCm - range.min) / (range.max - range.min)) * 100}%`)
    drawHero()
  }
  range.addEventListener('input', showWidth)
  showWidth()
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
    const title = `${colorName(sample.color)} ${GARMENT_NAME[sample.type].replace('Hoodie', 'hoodie')}`
    const detail = `${sample.widthCm} cm print on the ${PLACEMENT_NAME[sample.placement]}`
    const item = document.createElement('li')
    item.className = 'gallery-item'
    item.dataset.reveal = ''
    item.style.setProperty('--i', i)
    item.innerHTML = `<div class="backdrop gallery-stage"><svg role="img" aria-label="${title}, ${detail}"></svg></div><p><strong>${title}</strong><span>${detail}</span></p>`
    render(item.querySelector('svg'), sample)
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
  const links = new Map([...document.querySelectorAll('#nav-links a')].map(link => [link.hash.slice(1), link]))
  const observer = new IntersectionObserver(
    entries => {
      for (const entry of entries) {
        const link = links.get(entry.target.id)
        if (entry.isIntersecting) link.setAttribute('aria-current', 'true')
        else link.removeAttribute('aria-current')
      }
    },
    { rootMargin: '-45% 0px -50% 0px' },
  )
  links.forEach((_, id) => observer.observe($(id)))
}

initNav()
initHero()
initGallery()
initSegments()
reveal()
initSpy()
