import { createEngine } from '../web/studio-engine.js'

const $ = id => document.getElementById(id)
const number = id => Number($(id).value) || 0
const SCENE = ['light', 'background', 'framing']
let engine
let print = null

const say = (text, where = 'note') => { $(where).textContent = text }

const request = outputs => ({
  contractVersion: '0.1',
  requestId: crypto.randomUUID(),
  garment: { type: 'tshirt', color: $('color').value },
  prints: print ? [{
    imageUrl: print.url, placement: $('placement').value, widthCm: number('widthCm'),
    offsetXCm: number('offsetXCm'), offsetYCm: number('offsetYCm'),
  }] : [],
  camera: { angle: $('angle').value },
  outputs,
})
const scene = () => ({ ...Object.fromEntries(SCENE.map(k => [k, $(k).value])), quality: 'standard' })

const busy = on => {
  for (const b of document.querySelectorAll('button')) b.disabled = on
  $('progress').hidden = !on
}

const run = async (outputs, quality = $('quality').value) => {
  busy(true)
  const start = performance.now()
  const result = await engine.render(request(outputs), { scene: { ...scene(), quality }, onProgress: v => { $('progress').value = v } })
  busy(false)
  if (result.status === 'failed') say(result.error.message)
  else console.info(`Hotovo za ${Math.round(performance.now() - start)} ms, ${engine.threads} vláken`)
  return result
}

const draw = async quality => {
  const { imageUrl } = await run(['image'], quality)
  if (!imageUrl) return false
  URL.revokeObjectURL($('image').src)
  $('image').src = $('png').href = imageUrl
  $('image').hidden = $('png').hidden = false
  $('empty').hidden = true
  return true
}

/** Nejdriv rychly nahled, pak zvolena kvalita. */
const show = async () => {
  if (await draw('draft') && $('quality').value !== 'draft') await draw($('quality').value)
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
  try {
    print = await describe(url, name)
  } catch {
    print = null
    say('Obrázek se nepodařilo přečíst')
  }
}

const ask = async () => {
  busy(true)
  $('progress').removeAttribute('value')
  say('Claude navrhuje…')
  try {
    const { url, ...image } = print ?? {}
    const { garment, prints, camera } = request(['image'])
    const response = await fetch('/api/design', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({
        wish: $('wish').value,
        images: print ? [image] : [],
        current: { garment, prints: prints.map(p => ({ ...p, imageUrl: 'print-1' })), camera, scene: scene() },
      }),
    })
    const plan = await response.json()
    if (!response.ok) throw new Error(plan.error)
    $('color').value = plan.request.garment.color
    $('angle').value = plan.request.camera.angle
    for (const k of SCENE) $(k).value = plan.scene[k]
    const [p] = plan.request.prints
    if (p) for (const k of ['placement', 'widthCm', 'offsetXCm', 'offsetYCm']) $(k).value = p[k] ?? 0
    say(plan.note)
    await show()
  } catch (e) {
    say(e.message)
  } finally {
    busy(false)
  }
}

$('form').onsubmit = e => { e.preventDefault(); show() }
$('ask').onclick = ask
$('file').onchange = async e => {
  const [file] = e.target.files
  if (file) await usePrint(URL.createObjectURL(file), file.name)
}
$('model').onclick = async () => {
  const { modelUrl } = await run(['model'])
  if (modelUrl) Object.assign(document.createElement('a'), { href: modelUrl, download: 'tricko.glb' }).click()
}

busy(true)
try {
  engine = await createEngine()
  await usePrint(new URL('print.svg', import.meta.url).href, 'print.svg')
  await show()
} catch (e) {
  busy(false)
  say(e.message, 'empty')
}
