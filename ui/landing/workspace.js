// Živá ukázka na landing page: oblečení na otočném podiu a panely kolem něj.
// Kresbu oblečení bere beze změny z ../garments.js, tady je jen její předvedení.

import { GARMENTS, VIEW, drawGarment, el, placePrint, recolor } from '../garments.js'

const $ = id => document.getElementById(id)
const reduced = matchMedia('(prefers-reduced-motion: reduce)')

// Stejné barvy jako ve studiu. tint je odstín světla za oblečením.
export const COLORS = [
  { name: 'Black', hex: '#1a1a1a', tint: '#7f8dc4' },
  { name: 'White', hex: '#f4f4f2', tint: '#c3cbe6' },
  { name: 'Heather gray', hex: '#9a9ca1', tint: '#9aa5c8' },
  { name: 'Navy', hex: '#1f2a44', tint: '#5f7ecb' },
  { name: 'Bottle green', hex: '#264d3a', tint: '#58a583' },
  { name: 'Brick', hex: '#a8432f', tint: '#cf7a62' },
]
export const GARMENT_NAME = { tshirt: 'T-shirt', hoodie: 'hoodie' }
export const PLACEMENT_NAME = { front: 'front', back: 'back', 'left-sleeve': 'left sleeve', 'right-sleeve': 'right sleeve' }
export const findColor = hex => COLORS.find(c => c.hex === hex)
export const VIEW_BOX = `${VIEW.x} ${VIEW.y} ${VIEW.w} ${VIEW.h}`

// Ukázkový potisk z kontraktu (280 × 120).
const SAMPLE = { href: new URL('../../contract/examples/print.svg', import.meta.url).href, aspect: 120 / 280, name: 'Sample artwork' }

/** Nakreslí oblečení s potiskem (používá i galerie a dlaždice). */
export const renderLayout = (svg, { type, color, placement, widthCm, offsetYCm = 0, art = SAMPLE }) => {
  svg.replaceChildren()
  svg.setAttribute('viewBox', VIEW_BOX)
  const garment = drawGarment(svg, { type, color, side: placement === 'back' ? 'back' : 'front' })
  if (widthCm) placePrint(svg, { type, placement, widthCm, offsetYCm, href: art.href, aspect: art.aspect })
  garment.shade()
}

const state = { type: 'tshirt', color: COLORS[0].hex, placement: 'front', widthCm: 26, wanted: 26, art: SAMPLE }

/* ---------- Kam se potisk vejde ---------- */

// Svislý prostor pro potisk v cm: pod límcem nebo šňůrkami, nad kapsou nebo lemem.
const ROOM = {
  tshirt: { front: [11, 62], back: [7, 62] },
  hoodie: { front: [23, 44.5], back: [23, 60] },
}
const MAX_WIDTH = 40

/** Vysoký obrázek se musí vejít i na výšku, proto má menší největší šířku. */
const widthLimits = () => {
  const [top, bottom] = ROOM[state.type][state.placement]
  const max = Math.max(4, Math.min(MAX_WIDTH, Math.floor((bottom - top) / state.art.aspect)))
  return { min: Math.min(10, Math.max(2, Math.floor(max / 3))), max }
}

/** Střed potisku: co nejblíž středu místa, ale tak, aby nepřesáhl vymezený prostor. */
const printCenter = width => {
  const [x, anchor] = GARMENTS[state.type].anchors[state.placement]
  const [top, bottom] = ROOM[state.type][state.placement]
  const half = (width * state.art.aspect) / 2
  return [x, Math.min(Math.max(anchor, top + half), bottom - half)]
}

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
  const [cx, cy] = printCenter(width)
  const height = width * state.art.aspect
  const box = { x: cx - width / 2, y: cy - height / 2, width, height }
  const set = (node, attrs) => Object.entries(attrs).forEach(([key, value]) => node.setAttribute(key, value))
  const image = $('hero-garment').querySelector('.print image')
  if (image) set(image, box)
  set(guides.frame, { x: box.x - 0.7, y: box.y - 0.7, width: box.width + 1.4, height: box.height + 1.4 })
  const y = box.y + box.height + 21 * unit
  const tick = 6 * unit
  const right = box.x + box.width
  guides.line.setAttribute('d', `M${box.x} ${y - tick}V${y + tick}M${box.x} ${y}H${right}M${right} ${y - tick}V${y + tick}`)
  set(guides.pill, { x: cx - 29 * unit, y: y - 13 * unit, width: 58 * unit, height: 26 * unit, rx: 8 * unit })
  set(guides.text, { x: cx, y: y + 4.8 * unit, 'font-size': 13.5 * unit })
  guides.text.textContent = `${Math.round(width)} cm`
}

const draw = () => {
  renderLayout($('hero-garment'), state)
  layPrint(state.widthCm)
}

const sizeName = width => (width < 15 ? 'Small logo' : width < 23 ? 'Medium print' : width < 33 ? 'Standard print' : 'Oversized print')

/** Srovná posuvník s tím, co se na zvolené místo vejde, a přepíše hodnoty. */
const showWidth = () => {
  const range = $('hero-width')
  const { min, max } = widthLimits()
  state.widthCm = Math.min(Math.max(state.wanted, min), max)
  range.min = min
  range.max = max
  range.value = state.widthCm
  range.setAttribute('aria-valuetext', `${state.widthCm} centimeters`)
  range.closest('.slider').style.setProperty('--p', (state.widthCm - min) / (max - min))
  $('hero-width-value').textContent = state.widthCm
  $('hero-width-hint').textContent = sizeName(state.widthCm)
  $('hero-height').textContent = `${Math.round(state.widthCm * state.art.aspect)} cm tall`
}

/** Text pro čtečky se mění jen po dokončené volbě, ne při každém pohybu posuvníku. */
const describe = () => {
  const { name } = findColor(state.color)
  $('hero-garment-label').textContent =
    `${name} ${GARMENT_NAME[state.type]}, ${state.widthCm} cm print on the ${PLACEMENT_NAME[state.placement]}`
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
  // Výměna střihu: starý kus odejde nahoru, nový se spustí na podium.
  swap: () => ({
    out: [{ transform: 'none', opacity: 1 }, { transform: 'translateY(-18px) scale(0.98)', opacity: 0 }],
    in: [{ transform: 'translateY(-30px) scale(1.015)', opacity: 0 }, { transform: 'none', opacity: 1 }],
    time: [190, 640],
  }),
  // Předek a záda: oblečení se otočí i s podiem.
  flip: back => ({
    out: [{ transform: 'rotateY(0deg)' }, { transform: `rotateY(${back ? 90 : -90}deg)` }],
    in: [{ transform: `rotateY(${back ? -90 : 90}deg)` }, { transform: 'rotateY(0deg)' }],
    time: [260, 700],
  }),
  // Nový potisk se jemně prolne.
  art: () => ({ out: [{ opacity: 1 }, { opacity: 0.55 }], in: [{ opacity: 0.55 }, { opacity: 1 }], time: [140, 420] }),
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
  const { out: from, in: to, time } = TURNS[kind](state.placement === 'back')
  leaving = true
  const out = turn.animate(from, { duration: time[0], easing: 'cubic-bezier(0.5, 0, 0.9, 0.5)', fill: 'forwards' })
  // Pojistka: v kartě na pozadí se animace nemusí dokončit, výměna proběhnout musí.
  await Promise.race([out.finished.catch(() => {}), new Promise(done => setTimeout(done, 400))])
  draw()
  leaving = false
  arriving = turn.animate(to, { duration: time[1], easing: 'cubic-bezier(0.2, 0.9, 0.25, 1)' })
  out.cancel()
}

/* ---------- Hloubka: vrstvy scény se posouvají za kurzorem různě rychle ---------- */

// Vrstvy se posouvají přímo, ne přes CSS proměnnou: ta by při každém pohybu přepočítala celou scénu.
// Dál od oka (světlo) a blíž k oku (panely) jdou proti kurzoru, oblečení se natáčí za ním.
const LAYERS = [
  ['.env-halo', (x, y) => `translate3d(${x * -16}px, ${y * -9}px, 0)`],
  ['.env-key-blue', x => `rotate(${x * -2}deg)`],
  ['.env-key-violet', x => `rotate(${x * -2}deg)`],
  ['.garment-tilt', (x, y) => `translate3d(${x * 7}px, ${y * 3}px, 0) rotateX(${y * -2.2}deg) rotateY(${x * 6.5}deg)`],
  ['.col-left', (x, y) => `translate3d(${x * -11}px, ${y * -6}px, 0)`],
  ['.col-right', (x, y) => `translate3d(${x * -15}px, ${y * -8}px, 0)`],
]

const initDepth = () => {
  const scene = $('scene')
  const layers = LAYERS.map(([selector, move]) => [scene.querySelector(selector), move])
  // Pod 960 px jsou panely v mřížce pod oblečením a hloubku nemají.
  const wide = matchMedia('(min-width: 961px)')
  const target = { x: 0, y: 0 }
  const now = { x: 0, y: 0 }
  let running = false
  const step = () => {
    now.x += (target.x - now.x) * 0.07
    now.y += (target.y - now.y) * 0.07
    const settled = Math.abs(target.x - now.x) + Math.abs(target.y - now.y) < 0.002
    if (settled) Object.assign(now, target)
    const isHome = now.x === 0 && now.y === 0
    for (const [node, move] of layers) node.style.transform = isHome ? '' : move(now.x, now.y)
    running = !settled
    if (running) requestAnimationFrame(step)
  }
  const aim = (x, y) => {
    target.x = x
    target.y = y
    if (running) return
    running = true
    requestAnimationFrame(step)
  }
  scene.addEventListener('pointermove', event => {
    if (event.pointerType !== 'mouse' || reduced.matches || !wide.matches) return
    // Při tažení posuvníku se panely nesmí hýbat pod rukou.
    if (event.buttons) return
    aim((event.clientX / innerWidth) * 2 - 1, (event.clientY / innerHeight) * 2 - 1)
  })
  scene.addEventListener('pointerleave', () => aim(0, 0))
  wide.addEventListener('change', () => aim(0, 0))
}

/* ---------- Vlastní potisk: jen v téhle kartě, nikam se neodesílá ---------- */

const ART_HELP = 'PNG, JPG, WebP or SVG. It stays in this tab.'

const showArt = () => {
  const own = state.art !== SAMPLE
  $('art-image').src = state.art.href
  $('art-name').textContent = state.art.name
  $('art-note').textContent = own ? 'On the garment now' : 'Swap in your own image'
  $('art-label').textContent = own ? 'Replace' : 'Upload image'
  $('art-reset').hidden = !own
}

const setStatus = (text, isError = false) => {
  $('art-status').textContent = text
  $('art-status').classList.toggle('is-error', isError)
}

const setArt = art => {
  const old = state.art
  state.art = art
  showArt()
  showWidth()
  describe()
  transition('art')
  // Starý obrázek drží i plátno, uvolní se až po překreslení.
  if (old !== SAMPLE) setTimeout(() => URL.revokeObjectURL(old.href), 1000)
}

const useFile = file => {
  if (!file) return
  if (!file.type.startsWith('image/')) return setStatus(`${file.name} isn't an image. Try a PNG, JPG, WebP or SVG.`, true)
  const href = URL.createObjectURL(file)
  const image = new Image()
  image.onload = () => {
    const aspect = image.naturalWidth && image.naturalHeight ? image.naturalHeight / image.naturalWidth : 1
    setStatus(ART_HELP)
    setArt({ href, aspect, name: file.name })
    // Na mobilu je panel pod náhledem: výsledek musí být hned vidět.
    document.querySelector('.stage-view').scrollIntoView({ block: 'nearest' })
  }
  image.onerror = () => {
    URL.revokeObjectURL(href)
    setStatus(`${file.name} couldn't be loaded. Try another image.`, true)
  }
  image.src = href
}

const initArt = () => {
  const input = $('art-file')
  input.addEventListener('change', () => {
    useFile(input.files[0])
    input.value = '' // stejný soubor jde vybrat znovu
  })
  $('art-reset').addEventListener('click', () => {
    setStatus(ART_HELP)
    setArt(SAMPLE)
    input.focus()
  })
  // Obrázek jde pustit kamkoli do ateliéru, nejen na panel.
  const stage = $('workspace')
  let depth = 0
  const hasFile = event => event.dataTransfer?.types.includes('Files')
  stage.addEventListener('dragenter', event => {
    if (!hasFile(event)) return
    depth += 1
    stage.classList.add('is-dropping')
  })
  stage.addEventListener('dragover', event => hasFile(event) && event.preventDefault())
  stage.addEventListener('dragleave', event => {
    if (!hasFile(event)) return
    depth = Math.max(0, depth - 1)
    if (!depth) stage.classList.remove('is-dropping')
  })
  stage.addEventListener('drop', event => {
    if (!hasFile(event)) return
    event.preventDefault()
    depth = 0
    stage.classList.remove('is-dropping')
    useFile(event.dataTransfer.files[0])
  })
  showArt()
}

/* ---------- Ovládání ---------- */

const initSwatches = () => {
  const box = $('hero-swatches')
  const label = $('hero-color-name')
  COLORS.forEach(({ name, hex }, i) => {
    const swatch = document.createElement('label')
    swatch.className = 'swatch'
    swatch.innerHTML = `<input type="radio" name="hero-color" value="${hex}"${i === 0 ? ' checked' : ''}><span class="swatch-chip" style="--swatch:${hex}"></span><span class="visually-hidden">${name}</span>`
    // Název barvy se ukáže už při najetí, ne až po výběru.
    swatch.addEventListener('pointerenter', () => (label.textContent = name))
    swatch.addEventListener('pointerleave', () => (label.textContent = findColor(state.color).name))
    box.appendChild(swatch)
  })
}

const applyColor = () => {
  const { name, hex, tint } = findColor(state.color)
  recolor($('hero-garment'), hex)
  document.querySelectorAll('[data-thumb]').forEach(thumb => recolor(thumb, hex))
  $('hero-color-name').textContent = name
  $('scene').style.setProperty('--tint', tint)
  // Na světlé látce by světlá kóta zanikla.
  $('hero-guides').classList.toggle('on-light', hex === '#f4f4f2' || hex === '#9a9ca1')
}

export const initWorkspace = () => {
  document.querySelectorAll('[data-thumb]').forEach(thumb => renderLayout(thumb, { type: thumb.dataset.thumb, color: state.color }))
  initSwatches()
  buildGuides()
  initArt()
  showWidth()
  draw()
  applyColor()
  describe()

  const stage = $('workspace')
  const choose = (name, key, kind) =>
    document.querySelectorAll(`input[name="${name}"]`).forEach(input =>
      input.addEventListener('change', () => {
        state[key] = input.value
        stage.classList.toggle('is-back', state.placement === 'back')
        showWidth()
        describe()
        transition(kind)
      }),
    )
  choose('hero-garment', 'type', 'swap')
  choose('hero-area', 'placement', 'flip')

  $('hero-swatches').addEventListener('change', event => {
    state.color = event.target.value
    applyColor()
    describe()
  })

  const range = $('hero-width')
  range.addEventListener('input', () => {
    state.wanted = Number(range.value)
    showWidth()
    stage.classList.add('is-sizing')
    if (!leaving) glideWidth()
  })
  range.addEventListener('change', () => {
    describe()
    stage.classList.remove('is-sizing')
  })

  initDepth()

  // Klidový pohyb běží, jen když je ateliér vidět.
  new IntersectionObserver(([entry]) => stage.classList.toggle('is-visible', entry.isIntersecting)).observe(stage)
}
