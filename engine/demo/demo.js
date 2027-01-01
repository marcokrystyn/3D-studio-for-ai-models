import { CUTS, FABRICS, FRAMINGS, LIGHT_NAMES, RATIOS, SURFACE_COLORS, SURFACES, TECHNIQUES, TURNAROUND, TYPES } from '../web/catalog.js'
import { createEngine } from '../web/studio-engine.js'

const $ = id => document.getElementById(id)
const number = id => Number($(id).value) || 0
const SCENE = ['type', 'cut', 'fabric', 'light', 'surface', 'background', 'framing', 'ratio']
const PRINT = ['placement', 'widthCm', 'offsetXCm', 'offsetYCm']
const ANGLES = Object.fromEntries([...$('angle').options].map(o => [o.value, o.text]))
/** Co clovek nastavil sam, to Claude nema menit ani se na to ptat. */
const chosen = new Set()
let engine
let print = null
/** Dalsi potisky z navrhu Clauda, formular ukazuje jen prvni. */
let more = []
let made = false
let questions = []

for (const [id, list] of Object.entries({ type: TYPES, cut: CUTS, fabric: FABRICS, technique: TECHNIQUES, light: LIGHT_NAMES, surface: SURFACES, framing: FRAMINGS }))
  $(id).append(...Object.entries(list).map(([value, name]) => new Option(name, value)))
$('ratio').append(...Object.keys(RATIOS).map(r => new Option(r, r)))

const say = (text, where = 'note') => { $(where).textContent = text }
const make = (tag, props, ...children) => {
  const e = Object.assign(document.createElement(tag), props)
  e.append(...children)
  return e
}
const fill = (id, items) => {
  $(id).hidden = !items.length
  $(id).querySelector('ul').replaceChildren(...items)
}

const request = (outputs, url = print?.url) => ({
  contractVersion: '0.1',
  requestId: crypto.randomUUID(),
  garment: { type: 'tshirt', color: $('color').value },
  prints: print ? [
    { imageUrl: url, placement: $('placement').value, widthCm: number('widthCm'), offsetXCm: number('offsetXCm'), offsetYCm: number('offsetYCm') },
    ...more.map(m => ({ ...m.print, imageUrl: url })),
  ] : [],
  camera: { angle: $('angle').value },
  outputs,
})
const scene = quality => ({
  ...Object.fromEntries(SCENE.map(k => [k, $(k).value])),
  technique: [$('technique').value, ...more.map(m => m.technique)],
  allOver: $('allOver').checked,
  quality,
})

const busy = on => {
  for (const b of document.querySelectorAll('button')) b.disabled = on
  $('progress').hidden = !on
}

const showReport = list => fill('report', list.map(c => make('li', { className: c.ok ? '' : 'bad', textContent: `${c.name}: ${c.text}` })))

const showShot = ({ result, report, name }) => {
  $('image').src = $('png').href = result.imageUrl
  $('png').download = name
  $('image').hidden = $('png').hidden = false
  $('empty').hidden = true
  showReport(report)
}

const clearShots = () => {
  for (const i of $('shots').querySelectorAll('img')) URL.revokeObjectURL(i.src)
  $('shots').replaceChildren()
}

/** Vykresli uhly za sebou. Vic uhlu se ukaze jako nahledy pod obrazkem. */
const draw = async (angles, quality) => {
  clearShots()
  busy(true)
  const start = performance.now()
  const shots = await engine.renderSet(request(['image']), {
    angles,
    scene: scene(quality),
    onProgress: v => { $('progress').value = v },
    onShot: shot => {
      if (shot.result.status === 'failed') return say(shot.result.error.message)
      const first = !$('shots').children.length
      const button = make('button', { type: 'button', onclick: () => pick(button, shot) },
        make('img', { src: shot.result.imageUrl, alt: '' }), ANGLES[shot.angle])
      $('shots').append(button)
      if (first) pick(button, shot)
    },
  })
  $('shots').hidden = angles.length < 2
  busy(false)
  console.info(`Hotovo za ${Math.round(performance.now() - start)} ms, ${shots.length}×, ${engine.threads} vláken`)
  return shots.every(s => s.result.status === 'succeeded')
}
const pick = (button, shot) => {
  for (const b of $('shots').children) b.setAttribute('aria-pressed', b === button)
  showShot(shot)
}

/** Nejdriv rychly nahled, pak zvolena kvalita. */
const show = async (angles = [$('angle').value]) => {
  const quality = $('quality').value
  if (await draw(angles.slice(0, 1), 'draft') && (quality !== 'draft' || angles.length > 1)) await draw(angles, quality)
  made = true
}

/** Hlavni barvy potisku, aby Claude mohl posoudit kontrast. */
const describe = async (url, name) => {
  const image = new Image()
  image.src = url
  await image.decode()
  const context = new OffscreenCanvas(48, 48).getContext('2d')
  context.drawImage(image, 0, 0, 48, 48)
  const { data } = context.getImageData(0, 0, 48, 48)
  const counts = new Map()
  for (let i = 0; i < data.length; i += 4) {
    if (data[i + 3] < 128) continue
    const key = '#' + [0, 1, 2].map(k => Math.min(255, Math.round(data[i + k] / 32) * 32).toString(16).padStart(2, '0')).join('')
    counts.set(key, (counts.get(key) ?? 0) + 1)
  }
  const colors = [...counts].sort((a, b) => b[1] - a[1]).slice(0, 5).map(c => c[0])
  return { id: 'print-1', url, name, widthPx: image.naturalWidth, heightPx: image.naturalHeight, colors }
}

const usePrint = async (url, name) => {
  more = []
  try {
    print = await describe(url, name)
  } catch {
    print = null
    say('Obrázek se nepodařilo přečíst')
  }
}

const apply = plan => {
  $('color').value = plan.request.garment.color
  $('angle').value = plan.angles[0]
  for (const k of SCENE) $(k).value = plan.scene[k]
  $('allOver').checked = plan.scene.allOver
  const [first, ...rest] = plan.request.prints
  if (first) {
    for (const k of PRINT) $(k).value = first[k] ?? 0
    $('technique').value = plan.scene.technique[0]
  } else print = null
  more = rest.map((p, i) => ({ print: p, technique: plan.scene.technique[i + 1] }))
}

const ask = async (extra = {}) => {
  busy(true)
  $('progress').removeAttribute('value')
  say('Claude připravuje zadání…')
  $('questions').hidden = true
  try {
    const { url, ...image } = print ?? {}
    const { garment, prints, camera } = request(['image'], 'print-1')
    const { quality, ...look } = scene('standard')
    const response = await fetch('/api/design', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({
        wish: $('wish').value, images: print ? [image] : [], chosen: [...chosen], changing: made,
        current: { garment, prints, camera, scene: look }, ...extra,
      }),
    })
    const plan = await response.json()
    if (!response.ok) throw new Error(plan.error)
    if (plan.questions.length) {
      questions = plan.questions
      $('fields').replaceChildren(...questions.map(q => make('label', {}, q, make('input', { type: 'text' }))))
      $('questions').hidden = false
      say('')
      $('fields').querySelector('input').focus()
      return
    }
    fill('brief', [...plan.brief, ...plan.changes].map(textContent => make('li', { textContent })))
    $('pack').hidden = !plan.promptPack.length
    $('pack').querySelector('div').replaceChildren(...plan.promptPack.map(p =>
      make('label', {}, p.title, make('textarea', { rows: 5, readOnly: true, value: p.prompt }))))
    say(plan.note)
    if (!plan.renderTshirt) return
    apply(plan)
    await show(plan.angles)
  } catch (e) {
    say(e.message)
  } finally {
    busy(false)
  }
}

$('form').onsubmit = e => { e.preventDefault(); show() }
$('form').onchange = e => { if (e.target.id && !['wish', 'file'].includes(e.target.id)) chosen.add(e.target.id) }
$('ask').onclick = () => ask()
$('decide').onclick = () => ask({ decide: true })
$('answer').onclick = () => ask({
  answers: [...$('fields').querySelectorAll('input')].map((i, k) => ({ question: questions[k], answer: i.value || 'rozhodni za mě' })),
})
$('turn').onclick = () => show(TURNAROUND[$('type').value])
$('surface').onchange = () => { $('background').value = SURFACE_COLORS[$('surface').value] }
$('file').onchange = async e => {
  const [file] = e.target.files
  if (file) await usePrint(URL.createObjectURL(file), file.name)
}
$('model').onclick = async () => {
  busy(true)
  const { modelUrl, error } = await engine.render(request(['model']), { scene: scene('standard') })
  busy(false)
  if (modelUrl) make('a', { href: modelUrl, download: 'tricko.glb' }).click()
  else say(error.message)
}

fetch('/api/skills').then(r => r.json()).then(list =>
  $('skills').replaceChildren(...list.flatMap(s => [make('dt', { textContent: s.name }), make('dd', { textContent: s.description })]))).catch(() => {})

busy(true)
try {
  engine = await createEngine()
  await usePrint(new URL('print.svg', import.meta.url).href, 'print.svg')
  await show()
  made = false
} catch (e) {
  busy(false)
  say(e.message, 'empty')
}
