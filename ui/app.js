import { createMockup, EngineError } from './engine.js'
import { buildRequest, checkRequest } from './request.js'

const $ = id => document.getElementById(id)
const SVG = 'http://www.w3.org/2000/svg'

const COLORS = [
  { name: 'Černá', hex: '#1a1a1a' },
  { name: 'Bílá', hex: '#f4f4f2' },
  { name: 'Šedý melír', hex: '#9a9ca1' },
  { name: 'Námořní modrá', hex: '#1f2a44' },
  { name: 'Lahvově zelená', hex: '#264d3a' },
  { name: 'Cihlová', hex: '#a8432f' },
]

// Rozumné meze v UI. Kontrakt je zatím neurčuje, proto jsou jen tady.
const LIMITS = {
  front: { width: [1, 45], offset: 20 },
  back: { width: [1, 45], offset: 20 },
  'left-sleeve': { width: [1, 14], offset: 8 },
  'right-sleeve': { width: [1, 14], offset: 8 },
}
const DEFAULT_WIDTH = { front: 28, back: 30, 'left-sleeve': 8, 'right-sleeve': 8 }
const ANGLE_FOR = { front: 'front', back: 'back', 'left-sleeve': 'left', 'right-sleeve': 'right' }
const PLACEMENT_NAME = { front: 'předek', back: 'záda', 'left-sleeve': 'levý rukáv', 'right-sleeve': 'pravý rukáv' }

const state = {
  garment: 'tshirt',
  color: COLORS[0].hex,
  placement: 'front',
  angle: 'front',
  // Každé místo si pamatuje vlastní rozměry, aby se přepnutím neztratily.
  measures: Object.fromEntries(
    Object.entries(DEFAULT_WIDTH).map(([place, width]) => [place, { widthCm: width, offsetXCm: 0, offsetYCm: 0 }]),
  ),
  print: null, // { url, name, aspect }
  run: null, // AbortController běžícího požadavku
  doneKey: null, // nastavení, ze kterého vznikl poslední mockup
}

/* ---------- Schéma oblečení v centimetrech ---------- */

// Obrys a středy míst pro potisk, v cm; x doprava od středu, y dolů od výstřihu.
const GARMENT = {
  tshirt: {
    front: 'M -9 0 Q 0 8 9 0 L 20 3 L 36 16 L 30 27 L 26 23 L 26 72 L -26 72 L -26 23 L -30 27 L -36 16 L -20 3 Z',
    back: 'M -9 0 Q 0 2.5 9 0 L 20 3 L 36 16 L 30 27 L 26 23 L 26 72 L -26 72 L -26 23 L -30 27 L -36 16 L -20 3 Z',
    anchors: { front: [0, 21], back: [0, 23], 'left-sleeve': [29.5, 16.5], 'right-sleeve': [-29.5, 16.5] },
  },
  hoodie: {
    front: 'M -8 1 Q 0 8 8 1 L 21 4 L 41 50 L 34 53 L 27 24 L 27 70 L -27 70 L -27 24 L -34 53 L -41 50 L -21 4 Z',
    back: 'M -8 1 Q 0 3 8 1 L 21 4 L 41 50 L 34 53 L 27 24 L 27 70 L -27 70 L -27 24 L -34 53 L -41 50 L -21 4 Z',
    anchors: { front: [0, 24], back: [0, 28], 'left-sleeve': [28, 15], 'right-sleeve': [-28, 15] },
    frontDetails: [
      'M -13 3 Q -15 -11 0 -13 Q 15 -11 13 3 Q 8 -3 0 -3 Q -8 -3 -13 3 Z',
      'M -16 47 L 16 47 L 19 62 L -19 62 Z',
    ],
    backDetails: ['M -12 3 Q -14 -10 0 -12 Q 14 -10 12 3 Q 12 15 0 17 Q -12 15 -12 3 Z'],
    lines: ['M -4 5 L -5 17', 'M 4 5 L 5 17', 'M -27 66 L 27 66', 'M 38 45 L 31.5 48', 'M -38 45 L -31.5 48'],
  },
}

const VIEW = { x: -46, y: -15, w: 92, h: 92 }

const el = (name, attrs = {}, parent) => {
  const node = document.createElementNS(SVG, name)
  for (const [key, value] of Object.entries(attrs)) node.setAttribute(key, value)
  parent?.appendChild(node)
  return node
}

// Světlá nebo tmavá linka podle barvy oblečení, aby obrys byl vidět na šedém stole.
const lineFor = hex => {
  const [r, g, b] = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255)
  const light = 0.2126 * r + 0.7152 * g + 0.0722 * b
  return light > 0.55 ? 'rgba(0,0,0,.28)' : 'rgba(255,255,255,.22)'
}

const drawLayout = () => {
  const svg = $('layout')
  svg.replaceChildren()
  svg.setAttribute('viewBox', `${VIEW.x} ${VIEW.y} ${VIEW.w} ${VIEW.h}`)

  const defs = el('defs', {}, svg)
  const grid = el('pattern', { id: 'grid', width: 10, height: 10, patternUnits: 'userSpaceOnUse', x: 0, y: 0 }, defs)
  el('path', { d: 'M 5 0 V 10 M 0 5 H 10', class: 'grid-minor' }, grid)
  el('path', { d: 'M 0 0 V 10 M 0 0 H 10', class: 'grid-major' }, grid)
  el('rect', { x: VIEW.x, y: VIEW.y, width: VIEW.w, height: VIEW.h, fill: 'url(#grid)' }, svg)

  const shape = GARMENT[state.garment]
  const side = state.placement === 'back' ? 'back' : 'front'
  const stroke = lineFor(state.color)
  const body = el('g', { class: 'garment' }, svg)
  el('path', { d: shape[side], fill: state.color, stroke: 'rgba(0,0,0,.35)', 'stroke-width': 0.35, 'stroke-linejoin': 'round' }, body)
  for (const d of shape[`${side}Details`] ?? []) {
    el('path', { d, fill: state.color, stroke, 'stroke-width': 0.35, 'stroke-linejoin': 'round' }, body)
  }
  if (side === 'front') {
    for (const d of shape.lines ?? []) el('path', { d, fill: 'none', stroke, 'stroke-width': 0.35, 'stroke-linecap': 'round' }, body)
  } else if (state.garment === 'hoodie') {
    el('path', { d: 'M -27 66 L 27 66 M 38 45 L 31.5 48 M -38 45 L -31.5 48', fill: 'none', stroke, 'stroke-width': 0.35 }, body)
  }

  // Střed zvoleného místa a potisk posunutý podle zadaných cm.
  const [ax, ay] = shape.anchors[state.placement]
  const m = state.measures[state.placement]
  if (state.print) {
    const w = Number.isFinite(m.widthCm) && m.widthCm > 0 ? m.widthCm : 0
    const h = w * state.print.aspect
    const cx = ax + (Number.isFinite(m.offsetXCm) ? m.offsetXCm : 0)
    const cy = ay + (Number.isFinite(m.offsetYCm) ? m.offsetYCm : 0)
    const print = el('g', { class: 'print' }, svg)
    el('image', { href: state.print.url, x: cx - w / 2, y: cy - h / 2, width: w, height: h, preserveAspectRatio: 'none' }, print)
    el('rect', { x: cx - w / 2, y: cy - h / 2, width: w, height: h, class: 'print-frame' }, print)
  }
  const cross = el('g', { class: 'anchor' }, svg)
  el('path', { d: `M ${ax - 1.6} ${ay} H ${ax + 1.6} M ${ax} ${ay - 1.6} V ${ay + 1.6}` }, cross)

  // Měřítko 10 cm vlevo dole.
  const scale = el('g', { class: 'scale' }, svg)
  const sx = VIEW.x + 3
  const sy = VIEW.y + VIEW.h - 4
  el('path', { d: `M ${sx} ${sy - 1} V ${sy} H ${sx + 10} V ${sy - 1}` }, scale)
  const label = el('text', { x: sx + 11.5, y: sy + 0.6 }, scale)
  label.textContent = '10 cm'

  $('board-caption').textContent = state.print
    ? `Schéma, pohled ${side === 'back' ? 'zezadu' : 'zepředu'}. Křížek je střed místa: ${PLACEMENT_NAME[state.placement]}.`
    : `Schéma, pohled ${side === 'back' ? 'zezadu' : 'zepředu'}. Mřížka po 5 cm.`
}

/* ---------- Formulář ---------- */

const radios = name => [...document.querySelectorAll(`input[name="${name}"]`)]
const setRadio = (name, value) => radios(name).forEach(input => (input.checked = input.value === value))

const renderSwatches = () => {
  const box = $('swatches')
  for (const { name, hex } of COLORS) {
    const label = document.createElement('label')
    label.className = 'swatch'
    label.title = name
    label.innerHTML = `<input type="radio" name="color" value="${hex}"><span style="--swatch:${hex}"></span><span class="visually-hidden">${name}</span>`
    box.appendChild(label)
  }
  setRadio('color', state.color)
}

const setColor = (hex, fromCustom = false) => {
  state.color = hex.toLowerCase()
  $('color-value').textContent = state.color
  if (!fromCustom) $('color-custom').value = state.color
  setRadio('color', COLORS.some(c => c.hex === state.color) ? state.color : '')
  changed()
}

const showMeasures = () => {
  const m = state.measures[state.placement]
  const limit = LIMITS[state.placement]
  $('width').value = m.widthCm
  $('width').min = limit.width[0]
  $('width').max = limit.width[1]
  $('offset-x').value = m.offsetXCm
  $('offset-y').value = m.offsetYCm
  for (const id of ['offset-x', 'offset-y']) {
    $(id).min = -limit.offset
    $(id).max = limit.offset
  }
}

const readNumber = input => (input.value.trim() === '' ? NaN : Number(input.value))

const setPrint = file => {
  if (!file) return
  if (!file.type.startsWith('image/')) {
    $('print-hint').textContent = `Soubor ${file.name} není obrázek. Nahraj PNG, JPG, WebP nebo SVG.`
    $('print-hint').classList.add('is-error')
    return
  }
  const url = URL.createObjectURL(file)
  const image = new Image()
  image.onload = () => {
    if (state.print) URL.revokeObjectURL(state.print.url)
    const aspect = image.naturalWidth && image.naturalHeight ? image.naturalHeight / image.naturalWidth : 1
    state.print = { url, name: file.name, aspect }
    $('print-preview').src = url
    $('print-name').textContent = file.name
    $('drop-empty').hidden = true
    $('drop-full').hidden = false
    $('print-hint').textContent = 'Umístění a velikost nastavíš v dalším kroku.'
    $('print-hint').classList.remove('is-error')
    $('placement-step').disabled = false
    changed()
  }
  image.onerror = () => {
    URL.revokeObjectURL(url)
    $('print-hint').textContent = `Obrázek ${file.name} se nepodařilo načíst. Zkus jiný soubor.`
    $('print-hint').classList.add('is-error')
  }
  image.src = url
}

const removePrint = () => {
  if (state.print) URL.revokeObjectURL(state.print.url)
  state.print = null
  $('print-file').value = ''
  $('drop-empty').hidden = false
  $('drop-full').hidden = true
  $('print-hint').textContent = 'Bez potisku vznikne mockup čistého oblečení.'
  $('print-hint').classList.remove('is-error')
  $('placement-step').disabled = true
  changed()
}

/** Chyby v zadání, které uživatel opraví ve formuláři. */
const formErrors = () => {
  if (!state.print) return []
  const errors = []
  const m = state.measures[state.placement]
  const { width, offset } = LIMITS[state.placement]
  if (!Number.isFinite(m.widthCm) || m.widthCm < width[0] || m.widthCm > width[1]) {
    errors.push(`Šířka potisku musí být od ${width[0]} do ${width[1]} cm.`)
  }
  for (const [key, name] of [['offsetXCm', 'Posun doprava'], ['offsetYCm', 'Posun dolů']]) {
    if (!Number.isFinite(m[key]) || Math.abs(m[key]) > offset) errors.push(`${name} musí být od −${offset} do ${offset} cm.`)
  }
  return errors
}

const currentRequest = () =>
  buildRequest({
    garment: state.garment,
    color: state.color,
    angle: state.angle,
    // Zatím jde o lokální blob: adresu. Jak předat soubor enginu, kontrakt ještě neurčuje.
    print: state.print && { imageUrl: state.print.url, placement: state.placement, ...state.measures[state.placement] },
  })

const settingsKey = () => {
  const { requestId, ...rest } = currentRequest()
  return JSON.stringify(rest)
}

const showErrors = errors => {
  const list = $('form-errors')
  list.replaceChildren(...errors.map(text => Object.assign(document.createElement('li'), { textContent: text })))
  list.hidden = errors.length === 0
}

// Po každé změně nastavení: překreslit schéma a dát vědět, jestli mockup ještě sedí.
const changed = () => {
  drawLayout()
  if (!$('form-errors').hidden) showErrors(formErrors())
  if (state.doneKey && $('status').dataset.state === 'done') {
    $('status-detail').textContent =
      state.doneKey === settingsKey()
        ? 'Stáhni ho, nebo změň nastavení a vytvoř nový.'
        : 'Nastavení se od vytvoření změnilo. Nový mockup vytvoříš tlačítkem Vytvořit mockup.'
  }
}

/* ---------- Náhled a stavy ---------- */

const showTab = name => {
  const isLayout = name === 'layout'
  $('tab-layout').setAttribute('aria-selected', String(isLayout))
  $('tab-result').setAttribute('aria-selected', String(!isLayout))
  $('layout-view').hidden = !isLayout
  $('result-view').hidden = isLayout
  // Popisek patří ke schématu, u mockupu by mátl.
  $('board-caption').hidden = !isLayout
}

const STATUS = {
  idle: ['Čeká na zadání', 'Mockup vznikne po kliknutí na Vytvořit mockup.'],
  queued: ['Ve frontě', 'Engine převzal požadavek a brzy začne.'],
  running: ['Vytvářím mockup', 'Skládám oblečení, potisk a světlo. Chvíli to potrvá.'],
  done: ['Mockup je hotový', 'Stáhni ho, nebo změň nastavení a vytvoř nový.'],
  error: ['Mockup se nepodařilo vytvořit', ''],
}

const setStatus = (kind, detail) => {
  const [title, text] = STATUS[kind]
  $('status').dataset.state = kind
  $('stage').dataset.state = kind
  $('status-title').textContent = title
  $('status-detail').textContent = detail ?? text
  const isWorking = kind === 'queued' || kind === 'running'
  $('create').disabled = isWorking
  $('create').textContent = isWorking ? 'Vytvářím…' : 'Vytvořit mockup'
  $('retry').hidden = kind !== 'error'
  $('download').hidden = kind !== 'done'
}

const extension = url => {
  const match = new URL(url).pathname.match(/\.([a-z0-9]+)$/i)
  return match ? match[1].toLowerCase() : 'png'
}

const showResult = result => {
  if (result.status === 'queued' || result.status === 'running') return setStatus(result.status)
  if (result.status === 'failed') return setStatus('error', result.error?.message ?? 'Engine nevrátil důvod chyby.')
  // succeeded: UI chce jen obrázek, takže imageUrl musí být vyplněné.
  if (!result.imageUrl) return setStatus('error', 'Engine nevrátil obrázek mockupu.')
  const image = $('result-image')
  image.src = result.imageUrl
  image.hidden = false
  $('result-empty').hidden = true
  const link = $('download')
  link.href = result.imageUrl
  link.download = `mockup-${result.requestId}.${extension(result.imageUrl)}`
  setStatus('done')
}

const create = async () => {
  const errors = formErrors()
  showErrors(errors)
  if (errors.length) return

  const request = currentRequest()
  const problems = checkRequest(request)
  if (problems.length) {
    showErrors(problems.map(text => `Požadavek neodpovídá kontraktu: ${text}`))
    return
  }
  console.info('Požadavek pro engine', request)

  state.run?.abort()
  const run = new AbortController()
  state.run = run
  const key = settingsKey()
  // Starý mockup k novému nastavení nepatří, proto zmizí.
  state.doneKey = null
  $('result-image').hidden = true
  $('result-image').removeAttribute('src')
  $('result-empty').hidden = false
  showTab('result')
  setStatus('queued')
  try {
    const result = await createMockup(request, {
      signal: run.signal,
      onUpdate: update => {
        if (state.run === run && update.requestId === request.requestId) showResult(update)
      },
    })
    if (state.run === run && result?.status === 'succeeded') state.doneKey = key
  } catch (error) {
    if (run.signal.aborted) return
    setStatus('error', error instanceof EngineError ? error.message : 'Něco se nepovedlo. Zkus to prosím znovu.')
    if (!(error instanceof EngineError)) console.error(error)
  } finally {
    if (state.run === run) state.run = null
  }
}

/* ---------- Napojení ---------- */

const init = () => {
  renderSwatches()
  showMeasures()
  $('placement-step').disabled = true

  radios('garment').forEach(input =>
    input.addEventListener('change', () => {
      state.garment = input.value
      changed()
    }),
  )
  $('swatches').addEventListener('change', event => setColor(event.target.value))
  $('color-custom').addEventListener('input', event => setColor(event.target.value, true))

  radios('placement').forEach(input =>
    input.addEventListener('change', () => {
      state.placement = input.value
      // Úhel pohledu se nabídne k místu potisku; uživatel ho může změnit.
      state.angle = ANGLE_FOR[state.placement]
      setRadio('angle', state.angle)
      showMeasures()
      changed()
    }),
  )
  radios('angle').forEach(input =>
    input.addEventListener('change', () => {
      state.angle = input.value
      changed()
    }),
  )
  for (const [id, key] of [['width', 'widthCm'], ['offset-x', 'offsetXCm'], ['offset-y', 'offsetYCm']]) {
    $(id).addEventListener('input', () => {
      state.measures[state.placement][key] = readNumber($(id))
      changed()
    })
  }

  $('print-file').addEventListener('change', event => setPrint(event.target.files[0]))
  $('print-remove').addEventListener('click', removePrint)
  const drop = $('drop')
  drop.addEventListener('dragover', event => {
    event.preventDefault()
    drop.classList.add('is-over')
  })
  drop.addEventListener('dragleave', () => drop.classList.remove('is-over'))
  drop.addEventListener('drop', event => {
    event.preventDefault()
    drop.classList.remove('is-over')
    setPrint(event.dataTransfer.files[0])
  })

  $('tab-layout').addEventListener('click', () => showTab('layout'))
  $('tab-result').addEventListener('click', () => showTab('result'))
  $('form').addEventListener('submit', event => {
    event.preventDefault()
    create()
  })
  $('retry').addEventListener('click', create)

  setStatus('idle')
  drawLayout()
}

init()
