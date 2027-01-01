/**
 * Mockup engine v prohlizeci.
 *
 *   const engine = await createEngine()
 *   const result = await engine.render(request, { scene, onStatus, onProgress })
 *
 * `request` a `result` odpovidaji slozce contract/. `renderSet` udela vic uhlu
 * se stejnym svetlem a expozici.
 */
import { buildGlb } from './glb.js'
import { FABRICS, garmentFile, SURFACES, TECHNIQUES, TURNAROUND } from './catalog.js'
import { checkContrast, checkImage, checkPrints, exposure } from './quality.js'
import { checkRequest, imageSize, LIGHTS, PLACES, QUALITY, readScene, VIEWS } from './request.js'

const CHANNELS = 11
const ZOOM = { full: 1, detail: 2.1, macro: 8 }
const BAND = 16
/** Kolik radku navic potrebuje vyvolani, aby na sebe pasy navazaly. */
const MARGIN = 32
const MAX_PRINT = 1400
const TEXTURE = 2048

class MockupError extends Error {
  constructor(code, message) {
    super(message)
    this.code = code
  }
}

const startWorker = module => {
  const worker = new Worker(new URL('./worker.js', import.meta.url), { type: 'module' })
  const waiting = new Map()
  let next = 0
  const fail = message => {
    for (const { reject } of waiting.values()) reject(new Error(message))
    waiting.clear()
  }
  worker.onmessage = ({ data: { id, value, error } }) => {
    const job = waiting.get(id)
    waiting.delete(id)
    if (error) job?.reject(new Error(error))
    else job?.resolve(value)
  }
  worker.onerror = e => fail(e.message || 'Worker spadl')
  const call = (action, args, transfer = []) =>
    new Promise((resolve, reject) => {
      waiting.set(++next, { resolve, reject })
      worker.postMessage({ id: next, action, args }, transfer)
    })
  return { call, ready: call('init', { module }), stop: () => { worker.terminate(); fail('Engine byl zastaven') } }
}

const loadPrint = async (p, ink, allOver) => {
  const image = new Image()
  image.crossOrigin = 'anonymous'
  image.src = p.imageUrl
  try {
    await image.decode()
    let [w, h] = [image.naturalWidth, image.naturalHeight]
    if (!w || !h) throw new Error('prazdny obrazek')
    // Vektory se vykresli ostre, velke fotky se zmensi kvuli pameti.
    const vector = /\.svg($|[?#])|^data:image\/svg/i.test(p.imageUrl)
    const k = vector ? MAX_PRINT / Math.max(w, h) : Math.min(1, MAX_PRINT / Math.max(w, h))
    ;[w, h] = [Math.max(1, Math.round(w * k)), Math.max(1, Math.round(h * k))]
    const context = new OffscreenCanvas(w, h).getContext('2d')
    context.imageSmoothingQuality = 'high'
    context.drawImage(image, 0, 0, w, h)
    return {
      rgba: context.getImageData(0, 0, w, h).data,
      width: w,
      height: h,
      place: allOver ? PLACES.length : PLACES.indexOf(p.placement),
      ink,
      cm: p.widthCm,
      dx: p.offsetXCm ?? 0,
      dy: p.offsetYCm ?? 0,
    }
  } catch {
    throw new MockupError('print_unreadable', 'Obrázek potisku se nepodařilo načíst. Nahraj ho prosím znovu.')
  }
}

/** Kam namirit kameru: na potisk, ktery je z uhlu videt, v makru na jeho levy okraj. */
const aim = (request, scene, prints) => {
  if (scene.framing === 'full') return { focus: 5, x: 0, y: 0 }
  const side = request.camera.angle === 'back' ? 'back' : 'front'
  const sleeve = { left: 'left-sleeve', right: 'right-sleeve' }[request.camera.angle]
  const list = request.prints ?? []
  const p = list.find(p => p.placement === (sleeve ?? side)) ?? list.find(p => p.placement.endsWith('sleeve'))
  if (!p || scene.allOver) return { focus: PLACES.indexOf(sleeve ?? side), x: 0, y: sleeve ? 0 : -12 }
  const shift = scene.framing === 'macro' ? p.widthCm * 0.3 : 0
  return { focus: PLACES.indexOf(p.placement), x: (p.offsetXCm ?? 0) - shift, y: p.offsetYCm ?? 0 }
}

const hex = color => parseInt(color.slice(1), 16)

export const createEngine = async ({ threads } = {}) => {
  const response = await fetch(new URL('./studio_engine.wasm', import.meta.url))
  if (!response.ok) throw new Error('Nenašel se soubor studio_engine.wasm')
  const module = await WebAssembly.compile(await response.arrayBuffer())
  const count = threads ?? Math.max(1, Math.min(8, (navigator.hardwareConcurrency || 4) - 1))
  const workers = Array.from({ length: count }, () => startWorker(module))
  await Promise.all(workers.map(w => w.ready))
  let queue = Promise.resolve()
  const files = new Map()
  let worn

  /** Tvar tricka se stahuje, az kdyz je potreba. */
  const wear = async name => {
    if (worn === name) return
    if (!files.has(name)) {
      const r = await fetch(new URL(`./garments/${name}`, import.meta.url))
      if (!r.ok) throw new Error(`Chybí soubor ${name}`)
      files.set(name, new Uint8Array(await r.arrayBuffer()))
    }
    worn = undefined
    await all('garment', { data: files.get(name) })
    worn = name
  }

  const all = (action, args) => Promise.all(workers.map(w => w.call(action, args)))

  /** Rozda praci po kouscich tomu, kdo je zrovna volny. */
  const share = async (jobs, run) => {
    let next = 0
    await Promise.all(workers.map(async w => {
      while (next < jobs.length) await run(w, jobs[next++])
    }))
  }

  const image = async (request, scene, prints, { onProgress, gain }) => {
    const { spp } = QUALITY[scene.quality]
    const { width, height } = imageSize(scene)
    const at = aim(request, scene, prints)
    const [pixelCm] = await all('scene', {
      view: VIEWS.indexOf(request.camera.angle), width, height, zoom: ZOOM[scene.framing], ...at, light: LIGHTS[scene.light],
    })
    const pixels = new Float32Array(width * height * CHANNELS)
    const bands = Array.from({ length: Math.ceil(height / BAND) }, (_, i) => i * BAND)
    let done = 0
    await share(bands, async (w, y0) => {
      const y1 = Math.min(height, y0 + BAND)
      pixels.set(await w.call('rows', { y0, y1, width, spp, seed: 1, channels: CHANNELS }), y0 * width * CHANNELS)
      onProgress?.(++done / bands.length * 0.95)
    })
    const expose = gain ?? exposure(pixels, CHANNELS, request.garment.color)
    const out = new Uint8ClampedArray(width * height * 4)
    const step = Math.ceil(height / count)
    await share(Array.from({ length: Math.ceil(height / step) }, (_, i) => i * step), async (w, y0) => {
      const y1 = Math.min(height, y0 + step)
      const [a, b] = [Math.max(0, y0 - MARGIN), Math.min(height, y1 + MARGIN)]
      const part = pixels.slice(a * width * CHANNELS, b * width * CHANNELS)
      const rgba = await w.call('develop', { pixels: part, width, height: b - a, spp, exposure: expose }, [part.buffer])
      out.set(rgba.subarray((y0 - a) * width * 4, (y1 - a) * width * 4), y0 * width * 4)
    })
    const canvas = new OffscreenCanvas(width, height)
    canvas.getContext('2d').putImageData(new ImageData(out, width, height), 0, 0)
    onProgress?.(1)
    return {
      blob: await canvas.convertToBlob({ type: 'image/png' }),
      gain: expose,
      checks: checkImage({ pixels, rgba: out, channels: CHANNELS, request, scene, pixelCm }),
    }
  }

  const run = async (request, { scene, onStatus, onProgress, onReport, shared = {} } = {}) => {
    const result = (status, rest) => ({
      contractVersion: '0.1',
      requestId: typeof request?.requestId === 'string' && request.requestId ? request.requestId : 'unknown',
      status, imageUrl: null, modelUrl: null, error: null, ...rest,
    })
    try {
      const bad = checkRequest(request)
      if (bad) throw new MockupError('invalid_request', bad)
      let look
      try {
        look = readScene(scene, request.camera.angle)
      } catch (e) {
        throw new MockupError('invalid_request', e.message)
      }
      onStatus?.(result('running'))
      const inks = Object.keys(TECHNIQUES)
      const ink = i => inks.indexOf([look.technique].flat()[i] ?? [look.technique].flat()[0])
      const prints = await Promise.all((request.prints ?? []).map((p, i) => loadPrint(p, ink(i), look.allOver)))
      await wear(garmentFile(look, request.camera.angle))
      await all('paint', { garment: hex(request.garment.color), background: hex(look.background), fabric: Object.keys(FABRICS).indexOf(look.fabric), surface: Object.keys(SURFACES).indexOf(look.surface), prints })
      const urls = {}
      if (request.outputs.includes('image')) {
        const shot = await image(request, look, prints, { onProgress, gain: shared.gain })
        shared.gain ??= shot.gain
        urls.imageUrl = URL.createObjectURL(shot.blob)
        onReport?.([...checkPrints(request, look, prints, shared.set), ...checkContrast(request, prints), ...shot.checks])
      }
      if (request.outputs.includes('model'))
        urls.modelUrl = URL.createObjectURL(await buildGlb(await workers[0].call('model', { size: TEXTURE }), TEXTURE))
      return result('succeeded', urls)
    } catch (e) {
      if (!(e instanceof MockupError)) console.error(e)
      return result('failed', {
        error: e instanceof MockupError
          ? { code: e.code, message: e.message }
          : { code: 'render_failed', message: 'Obrázek se nepodařilo vytvořit. Zkus to prosím znovu.' },
      })
    }
  }

  const enqueue = (request, options) => {
    const job = queue.then(() => run(request, options))
    queue = job.catch(() => {})
    return job
  }

  return {
    threads: count,
    /** Pozadavky se pocitaji jeden po druhem. */
    render: enqueue,
    /**
     * Sada uhlu se stejnou barvou, svetlem i expozici. Vrati
     * `[{ angle, name, result, report }]`, `onShot` dostane kazdy zaber hned.
     */
    renderSet: async (request, { angles, onShot, ...options } = {}) => {
      const list = angles ?? TURNAROUND[options.scene?.type ?? 'ghost'] ?? ['front']
      const shared = { set: list.length > 1 }
      const shots = []
      for (const angle of list) {
        let report = []
        const one = { ...request, requestId: `${request.requestId}-${angle}`, camera: { angle }, outputs: ['image'] }
        const result = await enqueue(one, { ...options, shared, onReport: r => { report = r } })
        const shot = { angle, name: `mockup-${angle}.png`, result, report }
        shots.push(shot)
        onShot?.(shot)
        if (result.status === 'failed') break
      }
      return shots
    },
    stop: () => workers.forEach(w => w.stop()),
  }
}
