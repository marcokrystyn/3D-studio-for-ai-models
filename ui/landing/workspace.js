// Živá ukázka na landing page: ateliér s oblečením a panel s ovládáním.
// Kresbu oblečení bere beze změny z ../garments.js, tady je jen její předvedení.

import { GARMENTS, VIEW, drawGarment, el, placePrint, recolor } from '../garments.js'

const $ = id => document.getElementById(id)
const reduced = matchMedia('(prefers-reduced-motion: reduce)')

// Stejné barvy jako ve studiu. tint je odstín světla za oblečením.
export const COLORS = [
  { name: 'Black', hex: '#1a1a1a', tint: '#8792b8' },
  { name: 'White', hex: '#f4f4f2', tint: '#c9cede' },
  { name: 'Heather gray', hex: '#9a9ca1', tint: '#a4aabd' },
  { name: 'Navy', hex: '#1f2a44', tint: '#5f7ecb' },
  { name: 'Bottle green', hex: '#264d3a', tint: '#58a583' },
  { name: 'Brick', hex: '#a8432f', tint: '#cf7a62' },
]
export const GARMENT_NAME = { tshirt: 'T-shirt', hoodie: 'hoodie' }
export const PLACEMENT_NAME = { front: 'front', back: 'back', 'left-sleeve': 'left sleeve', 'right-sleeve': 'right sleeve' }
export const findColor = hex => COLORS.find(c => c.hex === hex)

const VIEW_BOX = `${VIEW.x} ${VIEW.y} ${VIEW.w} ${VIEW.h}`

// Ukázkový potisk z kontraktu (280 × 120).
const PRINT = { href: new URL('../../contract/examples/print.svg', import.meta.url).href, aspect: 120 / 280 }

/** Nakreslí oblečení s ukázkovým potiskem (používá i galerie). */
export const renderLayout = (svg, { type, color, placement, widthCm, offsetYCm = 0 }) => {
  svg.replaceChildren()
  svg.setAttribute('viewBox', VIEW_BOX)
  const garment = drawGarment(svg, { type, color, side: placement === 'back' ? 'back' : 'front' })
  placePrint(svg, { type, placement, widthCm, offsetYCm, ...PRINT })
  garment.shade()
}

const state = { type: 'tshirt', color: COLORS[0].hex, placement: 'front', widthCm: 26 }

// Na mikině zepředu začíná potisk až pod šňůrkami.
const offsetY = () => (state.type === 'hoodie' && state.placement === 'front' ? 3.5 : 0)

/* ---------- Kresba, kóta a popisky ---------- */

let shownWidth = state.widthCm // šířka na plátně, při animaci dobíhá k state.widthCm
const guides = {}
let unit = 0.16 // kolik cm kresby připadá na 1 px; kóta je tak na každé obrazovce stejně velká

const buildGuides = () => {
  const svg = $('hero-guides')
  svg.setAttribute('viewBox', VIEW_BOX)
  guides.frame = el('rect', { class: 'guide-frame', rx: 0.6 }, svg)
  guides.line = el('path', { class: 'guide-line' }, svg)
  guides.pill = el('rect', { class: 'guide-pill' }, svg)
  guides.text = el('text', { class: 'guide-text', 'text-anchor': 'middle' }, svg)
  new ResizeObserver(() => {
    if (!svg.clientWidth) return
    unit = VIEW.w / svg.clientWidth
    layPrint(shownWidth)
  }).observe(svg)
}

/** Posune potisk a kótu na danou šířku, bez překreslení celého oblečení. */
const layPrint = width => {
  shownWidth = width
  const [cx, anchorY] = GARMENTS[state.type].anchors[state.placement]
  const cy = anchorY + offsetY()
  const height = width * PRINT.aspect
  const box = { x: cx - width / 2, y: cy - height / 2, width, height }
  const set = (node, attrs) => Object.entries(attrs).forEach(([key, value]) => node.setAttribute(key, value))
  const image = $('hero-garment').querySelector('.print image')
  if (image) set(image, box)
  set(guides.frame, { x: box.x - 0.7, y: box.y - 0.7, width: box.width + 1.4, height: box.height + 1.4 })
  const y = box.y + box.height + 21 * unit
  const tick = 6 * unit
  const right = box.x + box.width
  guides.line.setAttribute('d', `M${box.x} ${y - tick}V${y + tick}M${box.x} ${y}H${right}M${right} ${y - tick}V${y + tick}`)
  set(guides.pill, { x: cx - 29 * unit, y: y - 13 * unit, width: 58 * unit, height: 26 * unit, rx: 13 * unit })
  set(guides.text, { x: cx, y: y + 4.8 * unit, 'font-size': 13.5 * unit })
  guides.text.textContent = `${Math.round(width)} cm`
}

const draw = () => {
  renderLayout($('hero-garment'), { ...state, offsetYCm: offsetY() })
  layPrint(state.widthCm)
}

const sizeName = width => (width < 15 ? 'Small logo' : width < 23 ? 'Medium print' : width < 33 ? 'Standard print' : 'Oversized print')

const showWidth = () => {
  const range = $('hero-width')
  const text = `${state.widthCm} cm`
  $('hero-width-value').textContent = text
  $('hero-width-hint').textContent = sizeName(state.widthCm)
  range.setAttribute('aria-valuetext', `${state.widthCm} centimeters`)
  range.closest('.ws-slider').style.setProperty('--p', (state.widthCm - range.min) / (range.max - range.min))
  $('spec-size').textContent = `${state.widthCm} × ${Math.round(state.widthCm * PRINT.aspect)} cm`
}

/** Popisky, které nezávisejí na posuvníku. Text pro čtečky se mění jen po dokončené volbě. */
const describe = () => {
  const { name } = findColor(state.color)
  $('spec-garment').textContent = `${name} ${GARMENT_NAME[state.type]}`
  $('ws-side').textContent = state.placement === 'back' ? 'Back view' : 'Front view'
  $('hero-garment-label').textContent =
    `${name} ${GARMENT_NAME[state.type]}, ${state.widthCm} cm print on the ${PLACEMENT_NAME[state.placement]}`
}

// Tečka u Live preview krátce blikne: náhled změnu přijal.
const ping = () => {
  const status = $('ws-status')
  status.classList.remove('is-pinged')
  void status.offsetWidth
  status.classList.add('is-pinged')
}

/* ---------- Přechody ---------- */

let widthFrame = 0
const glideWidth = () => {
  cancelAnimationFrame(widthFrame)
  if (reduced.matches) return layPrint(state.widthCm)
  const step = () => {
    const left = state.widthCm - shownWidth
    if (Math.abs(left) < 0.04) return layPrint(state.widthCm)
    layPrint(shownWidth + left * 0.24)
    widthFrame = requestAnimationFrame(step)
  }
  widthFrame = requestAnimationFrame(step)
}

const TURNS = {
  // Výměna střihu: starý kus odejde nahoru, nový přijde zdola.
  swap: () => ({
    out: [{ transform: 'none', opacity: 1 }, { transform: 'translateY(-16px) scale(0.97)', opacity: 0 }],
    in: [{ transform: 'translateY(26px) scale(0.97)', opacity: 0 }, { transform: 'none', opacity: 1 }],
  }),
  // Předek a záda: oblečení se otočí kolem svislé osy.
  flip: back => ({
    out: [{ transform: 'rotateY(0deg)' }, { transform: `rotateY(${back ? 90 : -90}deg)` }],
    in: [{ transform: `rotateY(${back ? -90 : 90}deg)` }, { transform: 'rotateY(0deg)' }],
  }),
}

let leaving = false
let arriving = null
const transition = async kind => {
  cancelAnimationFrame(widthFrame)
  // Během odchodu stačí změnit stav: nový kus se kreslí až v polovině přechodu.
  if (leaving) return
  if (reduced.matches) return draw()
  arriving?.cancel()
  const turn = $('garment-turn')
  const frames = TURNS[kind](state.placement === 'back')
  leaving = true
  const out = turn.animate(frames.out, { duration: kind === 'flip' ? 240 : 190, easing: 'cubic-bezier(0.5, 0, 0.9, 0.5)', fill: 'forwards' })
  // Pojistka: v kartě na pozadí se animace nemusí dokončit, výměna proběhnout musí.
  await Promise.race([out.finished.catch(() => {}), new Promise(done => setTimeout(done, 400))])
  draw()
  leaving = false
  arriving = turn.animate(frames.in, { duration: kind === 'flip' ? 620 : 560, easing: 'cubic-bezier(0.2, 0.9, 0.25, 1)' })
  out.cancel()
}

/* ---------- Hloubka: oblečení a světlo lehce sledují kurzor ---------- */

const initDepth = () => {
  const stage = $('ws-stage')
  const target = { x: 0, y: 0 }
  const now = { x: 0, y: 0 }
  let running = false
  const step = () => {
    now.x += (target.x - now.x) * 0.08
    now.y += (target.y - now.y) * 0.08
    const settled = Math.abs(target.x - now.x) + Math.abs(target.y - now.y) < 0.002
    if (settled) Object.assign(now, target)
    stage.style.setProperty('--tx', now.x.toFixed(4))
    stage.style.setProperty('--ty', now.y.toFixed(4))
    running = !settled
    if (running) requestAnimationFrame(step)
  }
  const aim = (x, y) => {
    target.x = x
    target.y = y
    if (!running) {
      running = true
      requestAnimationFrame(step)
    }
  }
  stage.addEventListener('pointermove', event => {
    if (event.pointerType !== 'mouse' || reduced.matches) return
    const box = stage.getBoundingClientRect()
    aim(((event.clientX - box.left) / box.width) * 2 - 1, ((event.clientY - box.top) / box.height) * 2 - 1)
  })
  stage.addEventListener('pointerleave', () => aim(0, 0))
}

/* ---------- Ovládání ---------- */

const initSwatches = () => {
  const box = $('hero-swatches')
  const label = $('hero-color-name')
  const showName = name => (label.textContent = name)
  COLORS.forEach(({ name, hex }, i) => {
    const swatch = document.createElement('label')
    swatch.className = 'hero-swatch'
    swatch.innerHTML = `<input type="radio" name="hero-color" value="${hex}"${i === 0 ? ' checked' : ''}><span class="swatch-dot" style="--swatch:${hex}"></span><span class="visually-hidden">${name}</span>`
    // Název barvy se ukáže už při najetí, ne až po výběru.
    swatch.addEventListener('pointerenter', () => showName(name))
    swatch.addEventListener('pointerleave', () => showName(findColor(state.color).name))
    box.appendChild(swatch)
  })
}

const applyColor = () => {
  const { name, hex, tint } = findColor(state.color)
  recolor($('hero-garment'), hex)
  document.querySelectorAll('[data-thumb]').forEach(thumb => recolor(thumb, hex))
  $('hero-color-name').textContent = name
  $('workspace').style.setProperty('--tint', tint)
  // Na světlé látce by světlá kóta zanikla.
  $('hero-guides').classList.toggle('on-light', hex === '#f4f4f2' || hex === '#9a9ca1')
}

export const initWorkspace = () => {
  document.querySelectorAll('[data-thumb]').forEach(thumb => {
    thumb.setAttribute('viewBox', VIEW_BOX)
    drawGarment(thumb, { type: thumb.dataset.thumb, color: state.color }).shade()
  })
  initSwatches()
  buildGuides()
  draw()
  applyColor()
  showWidth()
  describe()

  const choose = (name, key, kind) =>
    document.querySelectorAll(`input[name="${name}"]`).forEach(input =>
      input.addEventListener('change', () => {
        state[key] = input.value
        describe()
        ping()
        transition(kind)
      }),
    )
  choose('hero-garment', 'type', 'swap')
  choose('hero-area', 'placement', 'flip')

  $('hero-swatches').addEventListener('change', event => {
    state.color = event.target.value
    applyColor()
    describe()
    ping()
  })

  const range = $('hero-width')
  const workspace = $('workspace')
  range.addEventListener('input', () => {
    state.widthCm = Number(range.value)
    showWidth()
    workspace.classList.add('is-sizing')
    if (!leaving) glideWidth()
  })
  range.addEventListener('change', () => {
    describe()
    ping()
    workspace.classList.remove('is-sizing')
  })

  initDepth()

  // Klidový pohyb běží, jen když je ukázka vidět.
  new IntersectionObserver(([entry]) => workspace.classList.toggle('is-visible', entry.isIntersecting)).observe(workspace)
}
