import { createMockup, EngineError, IS_SAMPLE } from './engine.js'
import { buildRequest, checkRequest } from './request.js'
import { GARMENTS, SVG_NS, VIEW, drawGarment, drawPrintFrame, el, placePrint } from './garments.js'
import { syncSegments } from './glass.js'

const $ = id => document.getElementById(id)

const COLORS = [
  { name: 'Black', hex: '#1a1a1a' },
  { name: 'White', hex: '#f4f4f2' },
  { name: 'Heather gray', hex: '#9a9ca1' },
  { name: 'Navy', hex: '#1f2a44' },
  { name: 'Bottle green', hex: '#264d3a' },
  { name: 'Brick', hex: '#a8432f' },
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

const GARMENT_LABEL = { tshirt: 'T-shirt', hoodie: 'Hoodie' }
const PLACEMENT_LABEL = { front: 'Front', back: 'Back', 'left-sleeve': 'Left sleeve', 'right-sleeve': 'Right sleeve' }
const ANGLE_LABEL = { front: 'Front', back: 'Back', left: 'Left', right: 'Right', 'three-quarter': 'Three-quarter' }

// Texty chyb z enginu podle kódu z kontraktu. Když kód neznáme, použije se text od enginu.
const ERROR_TEXT = {
  invalid_request: "The engine couldn't read this request. Check your settings and try again.",
  print_unreadable: "Your artwork couldn't be read. Please upload it again.",
  render_failed: 'Rendering failed. Please try again.',
}

const state = {
  garment: 'tshirt',
  color: COLORS[0].hex,
  placement: 'front',
  angle: 'front',
  // Každé místo si pamatuje vlastní rozměry, aby se přepnutím neztratily.
  measures: Object.fromEntries(
    Object.entries(DEFAULT_WIDTH).map(([place, width]) => [place, { widthCm: width, offsetXCm: 0, offsetYCm: 0 }]),
  ),
  print: null, // { url, dataUrl, name, aspect }
  run: null, // AbortController běžícího požadavku
  doneKey: null, // nastavení, ze kterého vznikl poslední mockup
}

const side = () => (state.placement === 'back' ? 'back' : 'front')
const colorName = hex => COLORS.find(c => c.hex === hex)?.name ?? 'Custom'

/* ---------- Schéma oblečení v centimetrech (kresba je v garments.js) ---------- */

const drawLayout = () => {
  const svg = $('layout')
  svg.replaceChildren()
  svg.setAttribute('viewBox', `${VIEW.x} ${VIEW.y} ${VIEW.w} ${VIEW.h}`)

  const defs = el('defs', {}, svg)
  const grid = el('pattern', { id: 'grid', width: 10, height: 10, patternUnits: 'userSpaceOnUse', x: 0, y: 0 }, defs)
  el('path', { d: 'M 5 0 V 10 M 0 5 H 10', class: 'grid-minor' }, grid)
  el('path', { d: 'M 0 0 V 10 M 0 0 H 10', class: 'grid-major' }, grid)
  el('rect', { x: VIEW.x, y: VIEW.y, width: VIEW.w, height: VIEW.h, fill: 'url(#grid)' }, svg)

  const garment = drawGarment(svg, { type: state.garment, color: state.color, side: side() })

  // Pořadí: látka, potisk, světlo a záhyby přes obojí, nakonec rámeček a střed pro kontrolu.
  const [ax, ay] = GARMENTS[state.garment].anchors[state.placement]
  const box =
    state.print &&
    placePrint(svg, {
      type: state.garment,
      placement: state.placement,
      href: state.print.url,
      aspect: state.print.aspect,
      ...state.measures[state.placement],
    })
  garment.shade()
  if (box) drawPrintFrame(svg, box)
  const cross = el('g', { class: 'anchor' }, svg)
  el('path', { d: `M ${ax - 1.6} ${ay} H ${ax + 1.6} M ${ax} ${ay - 1.6} V ${ay + 1.6}` }, cross)

  // Měřítko 10 cm vlevo dole.
  const scale = el('g', { class: 'scale' }, svg)
  const sx = VIEW.x + 3
  const sy = VIEW.y + VIEW.h - 4
  el('path', { d: `M ${sx} ${sy - 1} V ${sy} H ${sx + 10} V ${sy - 1}` }, scale)
  const label = el('text', { x: sx, y: sy - 2.2 }, scale)
  label.textContent = '10 cm'

  updateCaption()
}

// Popisek nad náhledem: u rozvržení strana a mřížka, u mockupu jen upozornění na ukázková data.
const updateCaption = () => {
  const caption = $('board-caption')
  if ($('layout-view').hidden) {
    caption.hidden = !IS_SAMPLE || $('result-image').hidden
    const more = Object.assign(document.createElement('span'), { className: 'caption-more', textContent: ". It doesn't reflect your settings yet." })
    caption.replaceChildren('Sample result', more)
    return
  }
  const view = side() === 'back' ? 'Back view' : 'Front view'
  caption.hidden = false
  caption.textContent = state.print
    ? `${view}. The crosshair marks the center of the ${PLACEMENT_LABEL[state.placement].toLowerCase()}.`
    : `${view} on a 5 cm grid.`
}

/** Jen oblečení s potiskem, bez mřížky a značek: pro export a pro siluetu při vykreslování. */
const drawClean = (svg, href) => {
  svg.replaceChildren()
  svg.setAttribute('viewBox', `${VIEW.x} ${VIEW.y} ${VIEW.w} ${VIEW.h}`)
  const garment = drawGarment(svg, { type: state.garment, color: state.color, side: side() })
  if (state.print) {
    placePrint(svg, {
      type: state.garment,
      placement: state.placement,
      href,
      aspect: state.print.aspect,
      ...state.measures[state.placement],
    })
  }
  garment.shade()
}

/* ---------- Souhrn nastavení ---------- */

const formatCm = value => (Number.isFinite(value) ? `${Math.round(value * 10) / 10} cm` : '–')

const formatOffset = ({ offsetXCm: x, offsetYCm: y }) => {
  if (!Number.isFinite(x) || !Number.isFinite(y)) return '–'
  if (x === 0 && y === 0) return 'Centered'
  const parts = []
  if (x !== 0) parts.push(`${formatCm(Math.abs(x))} ${x > 0 ? 'right' : 'left'}`)
  if (y !== 0) parts.push(`${formatCm(Math.abs(y))} ${y > 0 ? 'down' : 'up'}`)
  return parts.join(', ')
}

const updateSummary = () => {
  const m = state.measures[state.placement]
  $('sum-garment').textContent = GARMENT_LABEL[state.garment]
  $('sum-color').textContent = colorName(state.color)
  $('sum-swatch').style.background = state.color
  $('sum-artwork').textContent = state.print?.name ?? 'None'
  $('sum-area').textContent = state.print ? PLACEMENT_LABEL[state.placement] : '–'
  $('sum-size').textContent = state.print ? `${formatCm(m.widthCm)} wide` : '–'
  $('sum-offset').textContent = state.print ? formatOffset(m) : '–'
  $('sum-camera').textContent = ANGLE_LABEL[state.angle]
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
  $('color-name').textContent = colorName(state.color)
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

const readAsDataUrl = file =>
  new Promise((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(reader.result)
    reader.onerror = () => reject(reader.error)
    reader.readAsDataURL(file)
  })

const setHint = (text, isError = false) => {
  $('print-hint').textContent = text
  $('print-hint').classList.toggle('is-error', isError)
}

const setPrint = file => {
  if (!file) return
  if (!file.type.startsWith('image/')) {
    setHint(`${file.name} isn't an image. Upload a PNG, JPG, WebP or SVG.`, true)
    return
  }
  const url = URL.createObjectURL(file)
  const image = new Image()
  image.onload = () => {
    if (state.print) URL.revokeObjectURL(state.print.url)
    const aspect = image.naturalWidth && image.naturalHeight ? image.naturalHeight / image.naturalWidth : 1
    const print = { url, dataUrl: null, name: file.name, aspect }
    state.print = print
    // Kopie obrázku jako data URL pro export rozvržení do PNG.
    readAsDataUrl(file).then(dataUrl => (print.dataUrl = dataUrl), () => {})
    $('print-preview').src = url
    $('print-name').textContent = file.name
    $('drop-empty').hidden = true
    $('drop-full').hidden = false
    setHint('Set the position and size in the next step.')
    $('placement-step').disabled = false
    changed()
  }
  image.onerror = () => {
    URL.revokeObjectURL(url)
    setHint(`${file.name} couldn't be loaded. Try another file.`, true)
  }
  image.src = url
}

const removePrint = () => {
  if (state.print) URL.revokeObjectURL(state.print.url)
  state.print = null
  $('print-file').value = ''
  $('drop-empty').hidden = false
  $('drop-full').hidden = true
  setHint("No artwork? You'll get a mockup of the blank garment.")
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
    errors.push(`Width must be between ${width[0]} and ${width[1]} cm.`)
  }
  for (const [key, name] of [['offsetXCm', 'Offset right'], ['offsetYCm', 'Offset down']]) {
    if (!Number.isFinite(m[key]) || Math.abs(m[key]) > offset) errors.push(`${name} must be between −${offset} and ${offset} cm.`)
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

// Po každé změně nastavení: překreslit schéma, souhrn a dát vědět, jestli mockup ještě sedí.
const changed = () => {
  drawLayout()
  const layout = $('layout')
  layout.classList.remove('is-updating')
  void layout.getBoundingClientRect()
  layout.classList.add('is-updating')
  updateSummary()
  syncSegments()
  if (!$('form-errors').hidden) showErrors(formErrors())
  if (state.doneKey && $('status').dataset.state === 'done') {
    $('status-detail').textContent =
      state.doneKey === settingsKey()
        ? 'Download it, or change the settings and create another.'
        : 'Your settings changed since this mockup was created. Select Create mockup to render a new one.'
  }
}

/* ---------- Náhled a stavy ---------- */

const showTab = name => {
  const isLayout = name === 'layout'
  for (const [id, selected] of [['tab-layout', isLayout], ['tab-result', !isLayout]]) {
    $(id).setAttribute('aria-selected', String(selected))
    $(id).tabIndex = selected ? 0 : -1
  }
  $('layout-view').hidden = !isLayout
  $('result-view').hidden = isLayout
  updateCaption()
  syncSegments()
}

const STATUS = {
  idle: ['Ready', 'Your mockup appears here after you select Create mockup.'],
  queued: ['Queued', 'The engine has your request and will start shortly.'],
  running: ['Rendering', 'Composing the garment, artwork and lighting. This takes a moment.'],
  done: ['Mockup ready', 'Download it, or change the settings and create another.'],
  error: ["Couldn't create the mockup", ''],
}

const setMockupExport = (href, filename) => {
  const link = $('export-mockup')
  if (href) {
    link.href = href
    link.download = filename
    link.removeAttribute('aria-disabled')
    link.removeAttribute('tabindex')
    $('export-hint').textContent = 'Your mockup is ready to download.'
  } else {
    link.removeAttribute('href')
    link.setAttribute('aria-disabled', 'true')
    link.tabIndex = -1
    $('export-hint').textContent = "The mockup image becomes available once it's rendered."
  }
}

const setStatus = (kind, detail) => {
  const [title, text] = STATUS[kind]
  $('status').dataset.state = kind
  $('stage').dataset.state = kind
  $('status-title').textContent = title
  $('status-detail').textContent = detail ?? text
  const isWorking = kind === 'queued' || kind === 'running'
  const create = $('create')
  create.disabled = isWorking
  create.classList.toggle('is-busy', isWorking)
  create.setAttribute('aria-busy', String(isWorking))
  $('create-label').textContent = isWorking ? 'Creating…' : 'Create mockup'
  $('retry').hidden = kind !== 'error'
  $('download').hidden = kind !== 'done'
  if (kind !== 'done') setMockupExport(null)
}

const extension = url => {
  const match = new URL(url).pathname.match(/\.([a-z0-9]+)$/i)
  return match ? match[1].toLowerCase() : 'png'
}

const showResult = result => {
  if (result.status === 'queued' || result.status === 'running') return setStatus(result.status)
  if (result.status === 'failed') {
    return setStatus('error', ERROR_TEXT[result.error?.code] ?? result.error?.message ?? "The engine didn't say what went wrong.")
  }
  // succeeded: UI chce jen obrázek, takže imageUrl musí být vyplněné.
  if (!result.imageUrl) return setStatus('error', "The engine didn't return a mockup image.")
  const image = $('result-image')
  image.src = result.imageUrl
  image.hidden = false
  $('result-empty').hidden = true
  updateCaption()
  const filename = `mockup-${result.requestId}.${extension(result.imageUrl)}`
  const link = $('download')
  link.href = result.imageUrl
  link.download = filename
  setStatus('done')
  setMockupExport(result.imageUrl, filename)
}

const create = async () => {
  const errors = formErrors()
  showErrors(errors)
  if (errors.length) return

  const request = currentRequest()
  const problems = checkRequest(request)
  if (problems.length) {
    showErrors(problems.map(text => `The request doesn't match the contract: ${text}.`))
    return
  }
  console.info('Engine request', request)

  state.run?.abort()
  const run = new AbortController()
  state.run = run
  const key = settingsKey()
  // Starý mockup k novému nastavení nepatří, proto zmizí.
  state.doneKey = null
  $('result-image').hidden = true
  $('result-image').removeAttribute('src')
  $('result-empty').hidden = false
  drawClean($('ghost'), state.print?.url)
  showTab('result')
  setStatus('queued')
  // Když je náhled mimo obrazovku, posuneme se k němu, aby byl průběh vidět.
  document.querySelector('.canvas').scrollIntoView({ block: 'nearest' })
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
    setStatus('error', error instanceof EngineError ? error.message : 'Something went wrong. Please try again.')
    if (!(error instanceof EngineError)) console.error(error)
  } finally {
    if (state.run === run) state.run = null
  }
}

/* ---------- Export rozvržení do PNG (bez mřížky a pomocných značek) ---------- */

const EXPORT_SIZE = 2048

const loadImage = src =>
  new Promise((resolve, reject) => {
    const image = new Image()
    image.onload = () => resolve(image)
    image.onerror = reject
    image.src = src
  })

const exportLayout = async () => {
  const button = $('export-layout')
  const hint = $('export-hint')
  if (state.print && !state.print.dataUrl) {
    hint.textContent = 'Your artwork is still loading. Try again in a moment.'
    return
  }
  button.disabled = true
  hint.textContent = 'Preparing your PNG…'
  try {
    const svg = document.createElementNS(SVG_NS, 'svg')
    svg.setAttribute('xmlns', SVG_NS)
    svg.setAttribute('width', EXPORT_SIZE)
    svg.setAttribute('height', EXPORT_SIZE)
    // Obrázek vložený jako data URL, jinak by ho prohlížeč v exportu nevykreslil.
    drawClean(svg, state.print?.dataUrl)

    const markup = new XMLSerializer().serializeToString(svg)
    const svgUrl = URL.createObjectURL(new Blob([markup], { type: 'image/svg+xml' }))
    const image = await loadImage(svgUrl)
    URL.revokeObjectURL(svgUrl)
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = EXPORT_SIZE
    canvas.getContext('2d').drawImage(image, 0, 0, EXPORT_SIZE, EXPORT_SIZE)
    const blob = await new Promise(resolve => canvas.toBlob(resolve, 'image/png'))
    if (!blob) throw new Error('PNG export failed')

    const link = document.createElement('a')
    link.href = URL.createObjectURL(blob)
    link.download = `layout-${state.garment}-${side()}-${state.color.slice(1)}.png`
    document.body.appendChild(link)
    link.click()
    link.remove()
    setTimeout(() => URL.revokeObjectURL(link.href), 5000)
    hint.textContent = 'Layout exported as PNG.'
  } catch (error) {
    console.error(error)
    hint.textContent = "Couldn't export the layout. Please try again."
  } finally {
    button.disabled = false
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
  // Záložky jdou přepínat i šipkami (vzor ARIA tabs).
  $('tab-layout').parentElement.addEventListener('keydown', event => {
    if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return
    event.preventDefault()
    const next = $('tab-layout').getAttribute('aria-selected') === 'true' ? 'result' : 'layout'
    showTab(next)
    $(next === 'layout' ? 'tab-layout' : 'tab-result').focus()
  })

  $('form').addEventListener('submit', event => {
    event.preventDefault()
    create()
  })
  $('retry').addEventListener('click', create)
  $('export-layout').addEventListener('click', exportLayout)
  $('export-mockup').addEventListener('click', event => {
    if ($('export-mockup').getAttribute('aria-disabled') === 'true') event.preventDefault()
  })

  $('sample-note').hidden = !IS_SAMPLE
  setStatus('idle')
  drawLayout()
  updateSummary()
}

init()
