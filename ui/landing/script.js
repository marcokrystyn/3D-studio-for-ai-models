import { reveal } from '../glass.js'
import { VIEW, drawGarment, placePrint, recolor } from '../garments.js'

const $ = id => document.getElementById(id)

// Stejné barvy jako ve studiu.
const COLORS = [
  { name: 'černá', hex: '#1a1a1a' },
  { name: 'bílá', hex: '#f4f4f2' },
  { name: 'šedý melír', hex: '#9a9ca1' },
  { name: 'námořní modrá', hex: '#1f2a44' },
  { name: 'lahvově zelená', hex: '#264d3a' },
  { name: 'cihlová', hex: '#a8432f' },
]
const GARMENT_NAME = { tshirt: 'Tričko', hoodie: 'Mikina' }
const PLACEMENT_NAME = { front: 'předek', back: 'záda', 'left-sleeve': 'levý rukáv', 'right-sleeve': 'pravý rukáv' }

// Ukázkový potisk z kontraktu (280 × 120).
const PRINT = { href: new URL('../../contract/examples/print.svg', import.meta.url).href, aspect: 120 / 280 }

const viewBox = `${VIEW.x} ${VIEW.y} ${VIEW.w} ${VIEW.h}`

const render = (svg, { type, color, placement, widthCm, offsetYCm = 0 }) => {
  svg.replaceChildren()
  svg.setAttribute('viewBox', viewBox)
  const garment = drawGarment(svg, { type, color, side: placement === 'back' ? 'back' : 'front' })
  placePrint(svg, { type, placement, widthCm, offsetYCm, ...PRINT })
  garment.shade()
}

/* ---------- Živá ukázka v hero ---------- */

const hero = { type: 'tshirt', color: COLORS[0].hex }
const WIDTH = { tshirt: 26, hoodie: 24 }
// Na mikině potisk začíná až pod konci šňůrek.
const OFFSET_Y = { tshirt: -3, hoodie: 1 }

const drawHero = () =>
  render($('hero-garment'), { type: hero.type, color: hero.color, placement: 'front', widthCm: WIDTH[hero.type], offsetYCm: OFFSET_Y[hero.type] })

const describeHero = () => {
  const name = COLORS.find(c => c.hex === hero.color)?.name ?? hero.color
  $('hero-garment-label').textContent = `${GARMENT_NAME[hero.type]}, ${name}, potisk na předku`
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
  document.querySelectorAll('input[name="hero-garment"]').forEach(input =>
    input.addEventListener('change', () => {
      hero.type = input.value
      const svg = $('hero-garment')
      svg.classList.remove('is-swapping')
      // Vynutí nové spuštění animace výměny střihu.
      void svg.getBoundingClientRect()
      drawHero()
      svg.classList.add('is-swapping')
      describeHero()
    }),
  )
  drawHero()
}

/* ---------- Ukázky rozvržení ---------- */

const SAMPLES = [
  { type: 'tshirt', color: '#1a1a1a', placement: 'front', widthCm: 28, offsetYCm: -4 },
  { type: 'hoodie', color: '#1f2a44', placement: 'back', widthCm: 24, offsetYCm: -3 },
  { type: 'tshirt', color: '#9a9ca1', placement: 'left-sleeve', widthCm: 9 },
  { type: 'hoodie', color: '#264d3a', placement: 'front', widthCm: 20, offsetYCm: 1 },
]

const initGallery = () => {
  const list = $('gallery')
  SAMPLES.forEach((sample, i) => {
    const colorName = COLORS.find(c => c.hex === sample.color).name
    const caption = `${GARMENT_NAME[sample.type]}, ${colorName}, ${PLACEMENT_NAME[sample.placement]}, ${sample.widthCm} cm`
    const item = document.createElement('li')
    item.className = 'gallery-item glass'
    item.dataset.reveal = ''
    item.style.setProperty('--i', i)
    item.innerHTML = `<div class="backdrop gallery-table"><svg role="img" aria-label="${caption}"></svg></div><p>${caption}</p>`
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
    toggle.setAttribute('aria-label', isOpen ? 'Zavřít menu' : 'Otevřít menu')
  }
  toggle.addEventListener('click', () => setOpen(!nav.classList.contains('is-open')))
  $('nav-links').addEventListener('click', event => {
    if (event.target.closest('a')) setOpen(false)
  })
  document.addEventListener('keydown', event => {
    if (event.key === 'Escape' && nav.classList.contains('is-open')) {
      setOpen(false)
      toggle.focus()
    }
  })
}

initNav()
initHero()
initGallery()
reveal()
