// Vytvoření modelu: zdroj vlevo, model na podložce uprostřed, výsledek a úpravy vpravo.

import * as studio from '../studio.js'
import { initSegments, syncSegments } from '../glass.js'
import { $, h, number, sentence, megabytes } from './dom.js'
import { createViewer } from './viewer.js'

const TYPES = ['image/png', 'image/jpeg', 'image/webp']
const MAX_BYTES = 40_000_000 // stejná mez jako save_picture

const CUTS = [['regular', 'Regular'], ['oversized', 'Oversized'], ['slim', 'Slim'], ['cropped', 'Cropped'], ['vneck', 'V-neck']]
const COLORS = [['#d8d8d8', 'Ash'], ['#1a1a1a', 'Black'], ['#1f3d2f', 'Forest'], ['#27344d', 'Navy'], ['#7d2e2b', 'Brick'], ['#c9a66b', 'Sand']]

// Balíčky dovedností mají jen popis, krátká jména známých předvoleb jsou tady.
const PRESET_NAMES = { default: 'Any object', draft: 'Quick draft', tee: 'T-shirt', hoodie: 'Hoodie', 'tee-pattern': 'T-shirt pattern', scad: 'OpenSCAD part' }
export const presetName = id => PRESET_NAMES[id] ?? sentence(id.replaceAll('-', ' ')).slice(0, -1)

const STAGES = {
  background: 'Removing the background',
  shape: 'Working out the shape',
  surface: 'Building the surface',
  colour: 'Adding color',
  pattern: 'Sewing the pattern',
  repair: 'Preparing it for print',
}
const PICTURE_STAGES = ['background', 'shape', 'surface', 'colour', 'repair']
const PATTERN_STAGES = ['pattern', 'repair']

const FORMATS = {
  stl: 'Shape only. Every slicer opens it.',
  '3mf': 'Shape, color and exact size in millimeters.',
  glb: 'Shape and color for web and 3D scenes, in meters.',
  obj: 'Shape and color for other 3D editors.',
}

const field = name => document.querySelector(`input[name="${name}"]:checked`)?.value

let viewer = null
let picture = null // { name, bytes?, path? }
let presets = [] // [{ id, description, height }]
let color = COLORS[0][0]
let job = null // { stages, at, started }
let reportJob = () => {}

/** Otevřený model: kroky úprav a místo, kde mezi nimi stojíme. */
let project = null // { steps: [{ id, summary }], at }
let editing = false

/* ---------- Zdroj: obrázek nebo střih ---------- */

const choice = (name, value, label, { checked, hint } = {}) =>
  h('label', { class: 'choice' },
    h('input', { type: 'radio', name, value, checked }),
    h('span', { class: 'choice-text' }, label, hint ? h('small', {}, hint) : null))

const setHeight = value => {
  $('height').value = value
  syncHeight()
}

const syncHeight = () => {
  const mm = Number($('height').value)
  const range = $('height-range')
  range.value = mm || range.min
  range.style.setProperty('--p', (range.value - range.min) / (range.max - range.min))
  const bad = heightError()
  $('height-hint').textContent = bad ?? (mm > 250 ? 'Taller than a common printer (250 mm). It can be split or scaled later.' : '')
  $('height-hint').classList.toggle('is-error', Boolean(bad))
  $('height').setAttribute('aria-invalid', String(Boolean(bad)))
}

const heightError = () => {
  const mm = Number($('height').value)
  return mm >= 20 && mm <= 2000 ? null : 'Enter a height between 20 and 2000 mm.'
}

const syncSource = () => {
  const pattern = field('from') === 'pattern'
  $('from-picture').hidden = pattern
  $('from-pattern').hidden = !pattern
  const height = pattern ? 120 : presets.find(p => p.id === field('preset'))?.height
  if (height) setHeight(height)
  $('source-error').textContent = ''
  syncSegments()
}

const syncColor = () => {
  const known = COLORS.find(([hex]) => hex === color)
  $('color-name').textContent = known ? known[1] : color
  $('color-custom').value = color
  document.querySelectorAll('input[name="color"]').forEach(input => { input.checked = input.value === color })
}

const setPicture = next => {
  picture = next
  const thumb = $('picture-thumb')
  if (thumb.src) URL.revokeObjectURL(thumb.src)
  thumb.hidden = !next.file
  if (next.file) thumb.src = URL.createObjectURL(next.file)
  else thumb.removeAttribute('src')
  $('picture').classList.add('has-picture')
  $('picture-name').textContent = next.name
  $('picture-hint').textContent = 'Click to choose another one.'
  $('source-error').textContent = ''
  document.querySelector('input[name="from"][value="picture"]').checked = true
  syncSource()
}

const takeFile = file => {
  if (!file) return
  if (!TYPES.includes(file.type)) return void ($('source-error').textContent = 'This file is not a PNG, JPG or WebP picture.')
  if (!file.size || file.size > MAX_BYTES) return void ($('source-error').textContent = 'The picture is empty or larger than 40 MB.')
  setPicture({ name: file.name, file })
}

/** Okno aplikace přebírá soubory samo a místo obsahu dá jejich cestu. */
const takePath = path => {
  const name = path.split(/[\\/]/).pop()
  if (!/\.(png|jpe?g|webp)$/i.test(name)) return void ($('source-error').textContent = 'This file is not a PNG, JPG or WebP picture.')
  setPicture({ name, path })
}

/* ---------- Model AI pro obrázek ---------- */

/** Vrátí { model } pro generate, nebo { missing } s modelem, který je potřeba stáhnout. */
const pictureModel = async () => {
  const [{ hardware }, models] = await Promise.all([studio.wizard(), studio.models()])
  const usable = models.filter(m => !m.blocked)
  const best = usable.find(m => m.id === hardware.selected_model)
  if (best?.downloaded) return { model: null }
  const other = usable.find(m => m.downloaded)
  if (other) return { model: other.id }
  return { missing: best, reason: hardware.reason }
}

export const syncModelNotice = async () => {
  const notice = $('model-notice')
  try {
    const { missing, reason, model } = await pictureModel()
    notice.hidden = model !== undefined
    if (notice.hidden) return
    notice.replaceChildren(
      missing
        ? h('p', {}, `Pictures need an AI model on this computer. ${missing.name} is a ${megabytes(missing.size_mb)} download.`)
        : h('p', {}, `${sentence(reason)} T-shirt patterns work without it.`),
      missing ? h('a', { class: 'text-link', href: '#settings' }, 'Get the model in Settings') : '',
    )
  } catch {
    notice.hidden = true // chybu řekne až samotné vytvoření
  }
}

/* ---------- Průběh ---------- */

const jobTitle = () => STAGES[job.stages[job.at]] ?? 'Creating the model'

const drawJob = () => {
  $('progress').hidden = !job
  $('create-button').disabled = Boolean(job)
  $('create-button').textContent = job ? 'Creating model' : 'Create model'
  $('stage-empty').hidden = Boolean(job || project)
  if (!job) return reportJob(null)
  const seconds = Math.round((Date.now() - job.started) / 1000)
  const time = seconds < 60 ? `${seconds} s` : `${Math.floor(seconds / 60)} min ${seconds % 60} s`
  // Přepsat jen změněný text, čtečka by jinak název fáze opakovala každou vteřinu.
  if ($('progress-title').textContent !== jobTitle()) $('progress-title').textContent = jobTitle()
  $('progress-time').textContent = time
  $('progress-steps').replaceChildren(
    ...job.stages.map((stage, i) => h('li', { class: i < job.at ? 'is-done' : i === job.at ? 'is-now' : '' }, h('span', { class: 'visually-hidden' }, STAGES[stage]))),
  )
  $('progress-hint').textContent = job.stages === PICTURE_STAGES ? 'This takes 10 seconds to 2 minutes. You can keep using the app.' : ''
  reportJob(`${jobTitle()}, ${time}`)
}

const create = async () => {
  if (job) return
  const error = text => { $('source-error').textContent = text }
  const pattern = field('from') === 'pattern'
  if (heightError()) return $('height').focus()
  if (!pattern && !picture) {
    error('Choose a picture first.')
    return $('picture-file').focus()
  }
  error('')
  const options = { height_mm: Number($('height').value) }
  const source = picture
  const preset = pattern ? 'tee-pattern' : field('preset') ?? 'default'
  if (pattern) Object.assign(options, { cut: field('cut'), color })

  job = { stages: pattern ? PATTERN_STAGES : PICTURE_STAGES, at: 0, started: Date.now() }
  drawJob()
  const clock = setInterval(drawJob, 1000)
  try {
    let imagePath
    if (!pattern) {
      const { model, missing, reason } = await pictureModel()
      if (model === undefined) throw new Error(missing ? `${missing.name} is not downloaded yet. Get it in Settings.` : reason)
      if (model) options.model = model
      source.path ??= await studio.savePicture(new Uint8Array(await source.file.arrayBuffer()))
      imagePath = source.path
    }
    const summary = await studio.generate({ imagePath, preset, options })
    await open({ steps: [{ id: summary.mesh_id, summary }], at: 0 })
  } catch (reason) {
    error(sentence(reason.message))
  } finally {
    clearInterval(clock)
    job = null
    drawJob()
  }
}

/* ---------- Otevřený model ---------- */

const open = async (next, options) => {
  project = next
  $('edit-error').textContent = ''
  await showStep(options)
}

/** Otevře model z knihovny i s předchozími verzemi, aby šlo o krok zpět. */
export const openEntry = (entry, entries) => {
  const steps = []
  for (let e = entry; e && steps.length < 50; e = entries.find(other => other.id === e.parent)) steps.unshift({ id: e.id, entry: e })
  return open({ steps, at: steps.length - 1 })
}

const showStep = async ({ keepView = false } = {}) => {
  const mine = project
  const step = mine.steps[mine.at]
  const fresh = () => project === mine && mine.steps[mine.at] === step
  $('stage-empty').hidden = true
  const [loaded] = await Promise.all([
    step.summary ?? studio.validate(step.id),
    studio.preview(step.id).then(
      buffer => fresh() && viewer?.show(buffer, { keepView }),
      reason => {
        if (!fresh()) return
        viewer?.clear()
        $('edit-error').textContent = `The preview is not available. ${sentence(reason.message)}`
      },
    ),
  ])
  step.summary = loaded
  if (fresh()) drawModel()
}

const drawModel = () => {
  const { steps, at } = project
  const { size_mm: size, triangles, printable, issues = [], notes = [] } = steps[at].summary
  const first = $('model').hidden
  $('model').hidden = false
  $('verdict').textContent = printable ? 'Ready to print' : 'Not printable yet'
  $('verdict').classList.toggle('is-bad', !printable)
  const mm = value => Math.round(value * 10) / 10
  $('facts').replaceChildren(
    ...[['Height', `${mm(size[2])} mm`], ['Width', `${mm(size[0])} mm`], ['Depth', `${mm(size[1])} mm`], ['Triangles', number(triangles)]]
      .map(([name, value]) => h('div', {}, h('dt', {}, name), h('dd', {}, value))),
  )
  $('issues').replaceChildren(
    ...issues.map(issue =>
      h('li', { class: `issue is-${issue.level === 'error' ? 'error' : 'warning'}` },
        h('p', {}, h('span', { class: 'visually-hidden' }, issue.level === 'error' ? 'Problem: ' : 'Warning: '), issue.text),
        issue.fix ? h('button', { type: 'button', class: 'text-link', 'data-edit': true, onclick: () => edit(issue.fix) }, fixName(issue.fix)) : null)),
    ...notes.map(note => h('li', { class: 'issue' }, h('p', {}, note))),
  )
  for (const input of document.querySelectorAll('[data-from-size]')) input.value = mm(size[2])
  $('saved').replaceChildren()
  lockEdits()
  if (first) {
    viewer?.redraw()
    syncSegments()
  }
}

const fixName = fix => {
  const [name, value] = fix.split(' ')
  if (name === 'scale') return `Scale to ${Math.round(Number(value) * 100)} %`
  return { repair: 'Repair it', keep: 'Keep only the largest part' }[name] ?? `Apply: ${fix}`
}

/* ---------- Úpravy: každá pošle příkaz podle apparel-studio/docs/MCP_TOOLS.md ---------- */

const lockEdits = () => {
  document.querySelectorAll('[data-edit]').forEach(button => { button.disabled = editing })
  $('undo').disabled = editing || !project?.at
  $('redo').disabled = editing || !project || project.at === project.steps.length - 1
  $('save-button').disabled = editing
  $('model').setAttribute('aria-busy', String(editing))
}

const busyWith = async run => {
  if (editing) return
  editing = true
  lockEdits()
  $('edit-error').textContent = ''
  try {
    await run()
  } catch (reason) {
    $('edit-error').textContent = sentence(reason.message)
  } finally {
    editing = false
    lockEdits()
  }
}

const edit = instruction =>
  busyWith(async () => {
    const mine = project
    const step = mine.steps[mine.at]
    const summary = await studio.refine(step.id, instruction)
    if (project !== mine) return // mezitím se dopočítal jiný model, úprava zůstala v knihovně
    if (summary.mesh_id === step.id) throw new Error('This changed nothing on the model.')
    mine.steps = [...mine.steps.slice(0, mine.at + 1), { id: summary.mesh_id, summary }]
    mine.at++
    await showStep({ keepView: true })
  })

const travel = by =>
  busyWith(async () => {
    project.at += by
    await showStep({ keepView: true })
  })

/** Řádek s hodnotou: příkaz se pošle až po kontrole meze. */
const valueEdit = ({ label, unit, min, max, step = 1, value, command, fromSize }) => {
  const id = `edit-${command.replaceAll(' ', '-')}`
  const input = h('input', { class: 'number', type: 'number', id, min, max, step, value, inputmode: 'decimal', 'data-from-size': fromSize })
  const apply = () => {
    const n = Number(input.value)
    const bad = !input.value || !(n >= min && n <= max)
    input.setAttribute('aria-invalid', String(bad))
    if (bad) $('edit-error').textContent = `${label}: enter a number between ${min} and ${max.toLocaleString('en-US')}.`
    else edit(`${command} ${n}`)
  }
  return h('form', { class: 'edit', novalidate: true, onsubmit: event => { event.preventDefault(); apply() } },
    h('label', { for: id }, label),
    h('span', { class: 'unit' }, input, ` ${unit}`),
    h('button', { class: 'text-link', 'data-edit': true, 'aria-label': `Apply ${label.toLowerCase()}` }, 'Apply'))
}

const buttons = (label, items) =>
  h('div', { class: 'edit', role: 'group', 'aria-label': label },
    h('span', {}, label),
    h('span', { class: 'pair' }, items.map(([text, command, name]) =>
      h('button', { type: 'button', class: 'tool tool-text', 'data-edit': true, 'aria-label': name, onclick: () => edit(command) }, text))))

const colorEdit = () => {
  const input = h('input', { type: 'color', id: 'edit-color', value: '#1f3d2f' })
  return h('form', { class: 'edit', onsubmit: event => { event.preventDefault(); edit(`color ${input.value}`) } },
    h('label', { for: 'edit-color' }, 'Color'), h('span', { class: 'unit' }, input),
    h('button', { class: 'text-link', 'data-edit': true, 'aria-label': 'Apply color' }, 'Apply'))
}

const buildEdits = () => {
  const axes = (verb, command) => ['x', 'y', 'z'].map(axis => [axis.toUpperCase(), command(axis), `${verb} ${axis.toUpperCase()}`])
  $('edits').append(
    valueEdit({ label: 'Height', unit: 'mm', min: 1, max: 5000, command: 'height', value: 100, step: 'any', fromSize: true }),
    colorEdit(),
    buttons('Turn by 90°', axes('Turn by 90° around', axis => `rotate ${axis} 90`)),
    valueEdit({ label: 'Smooth', unit: 'passes', min: 1, max: 50, command: 'smooth', value: 3 }),
    valueEdit({ label: 'Thicken', unit: 'mm', min: 0.1, max: 50, step: 0.1, command: 'thicken', value: 0.5 }),
    h('details', { class: 'more' },
      h('summary', {}, 'More edits'),
      valueEdit({ label: 'Flat base', unit: 'mm', min: 0.05, max: 100, step: 'any', command: 'flat base', value: 1 }),
      valueEdit({ label: 'Simplify', unit: 'triangles', min: 100, max: 5000000, step: 100, command: 'simplify', value: 20000 }),
      buttons('Mirror', axes('Mirror along', axis => `mirror ${axis}`)),
      buttons('Fix', [['Stand up', 'stand'], ['Largest part', 'keep largest'], ['Repair', 'repair']]),
    ),
  )
}

/* ---------- Uložení ---------- */

const copy = async (text, button) => {
  await navigator.clipboard.writeText(text)
  button.textContent = 'Copied'
  setTimeout(() => { button.textContent = 'Copy path' }, 1600)
}

const save = () =>
  busyWith(async () => {
    const format = field('format')
    const button = $('save-button')
    button.textContent = `Saving ${format.toUpperCase()}`
    try {
      const path = await studio.save(project.steps[project.at].id, format)
      const link = h('button', { type: 'button', class: 'text-link' }, 'Copy path')
      link.addEventListener('click', () => copy(path, link).catch(() => getSelection().selectAllChildren($('saved').querySelector('.path'))))
      $('saved').replaceChildren(
        h('p', {}, studio.IS_SAMPLE ? 'The app would save it to' : 'Saved to'),
        h('p', { class: 'path' }, path),
        link,
      )
      $('saved').scrollIntoView({ block: 'nearest' })
    } finally {
      button.textContent = `Save ${field('format').toUpperCase()}`
    }
  })

const syncFormat = () => {
  $('format-hint').textContent = FORMATS[field('format')]
  $('save-button').textContent = `Save ${field('format').toUpperCase()}`
  $('saved').replaceChildren()
}

/* ---------- Start ---------- */

const loadPresets = async () => {
  const { packs } = await studio.skills()
  const all = packs.flatMap(pack => Object.entries(pack.presets ?? {}))
  const order = Object.keys(PRESET_NAMES)
  const rank = id => (order.includes(id) ? order.indexOf(id) : order.length)
  presets = all
    .filter(([, p]) => p.source === 'image')
    .map(([id, p]) => ({ id, description: p.description, height: p.height_mm }))
    .sort((a, b) => rank(a.id) - rank(b.id))
  $('presets').replaceChildren(...presets.map((p, i) => choice('preset', p.id, presetName(p.id), { checked: i === 0, hint: PRESET_NAMES[p.id] && p.id !== 'draft' ? null : p.description })))
}

// Panely zakrývají kraj plátna jen v širokém okně, v úzkém jsou pod ním.
const wide = matchMedia('(min-width: 1001px)')
const insets = () => {
  const edge = { left: 0, right: 0, top: 24, bottom: 76 }
  if (!wide.matches) return edge
  const pane = id => ($(id).hidden ? 0 : $(id).offsetWidth + 16)
  return { ...edge, left: pane('source'), right: pane('model') }
}

export const initCreate = async onJob => {
  reportJob = onJob

  $('cuts').append(...CUTS.map(([id, name], i) => choice('cut', id, name, { checked: i === 0 })))
  $('colors').append(...COLORS.map(([hex, name]) => {
    const chip = h('span', { class: 'swatch-chip' })
    chip.style.setProperty('--swatch', hex)
    return h('label', { class: 'swatch', title: name }, h('input', { type: 'radio', name: 'color', value: hex, 'aria-label': name }), chip)
  }))
  buildEdits()
  syncColor()
  syncFormat()
  syncHeight()
  initSegments()

  try {
    viewer = createViewer($('canvas'), $('marks'), insets)
  } catch (reason) {
    console.error(reason)
  }
  if (!viewer) {
    $('view-tools').hidden = true
    $('stage-empty').textContent = 'The 3D preview needs WebGL 2, which is off on this computer. Creating and saving still work.'
  }

  $('source').addEventListener('submit', event => {
    event.preventDefault()
    create()
  })
  $('source').addEventListener('change', event => {
    if (event.target.name === 'from' || event.target.name === 'preset') syncSource()
    if (event.target.name === 'color') {
      color = event.target.value
      syncColor()
    }
  })
  $('color-custom').addEventListener('input', event => {
    color = event.target.value
    syncColor()
  })
  $('height').addEventListener('input', syncHeight)
  $('height-range').addEventListener('input', event => setHeight(event.target.value))
  $('picture-file').addEventListener('change', event => {
    takeFile(event.target.files[0])
    event.target.value = '' // stejný soubor jde vybrat znovu
  })

  const stage = $('screen-create')
  const dropping = on => stage.classList.toggle('is-dropping', on)
  stage.addEventListener('dragover', event => {
    event.preventDefault()
    dropping(true)
  })
  stage.addEventListener('dragleave', event => { if (!stage.contains(event.relatedTarget)) dropping(false) })
  stage.addEventListener('drop', event => {
    event.preventDefault()
    dropping(false)
    takeFile(event.dataTransfer.files[0])
  })
  studio.on('tauri://drag-enter', () => dropping(true))
  studio.on('tauri://drag-leave', () => dropping(false))
  studio.on('tauri://drag-drop', ({ paths }) => {
    dropping(false)
    if (paths?.[0] && !stage.hidden) takePath(paths[0])
  })

  studio.on('generate-progress', stageName => {
    if (!job) return
    const at = job.stages.indexOf(stageName)
    if (at >= 0) job.at = at
    drawJob()
  })

  $('undo').addEventListener('click', () => travel(-1))
  $('redo').addEventListener('click', () => travel(1))
  $('save-button').addEventListener('click', save)
  document.querySelectorAll('input[name="format"]').forEach(input => input.addEventListener('change', syncFormat))
  $('zoom-in').addEventListener('click', () => viewer.zoom(1.25))
  $('zoom-out').addEventListener('click', () => viewer.zoom(1 / 1.25))
  $('view-reset').addEventListener('click', () => viewer.reset())

  try {
    await loadPresets()
  } catch (reason) {
    $('source-error').textContent = sentence(reason.message)
  }
  syncSource()
}
