/**
 * Mockup engine v prohlizeci.
 *
 *   const engine = await createEngine()
 *   const result = await engine.render(request, { scene, onStatus, onProgress })
 *
 * `request` a `result` odpovidaji slozce contract/.
 */
import { buildGlb } from './glb.js'
import { checkRequest, LIGHTS, PLACES, QUALITY, readScene, VIEWS } from './request.js'

const CHANNELS = 10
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

const loadPrint = async p => {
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
      place: PLACES.indexOf(p.placement),
      cm: p.widthCm,
      dx: p.offsetXCm ?? 0,
      dy: p.offsetYCm ?? 0,
    }
  } catch {
    throw new MockupError('print_unreadable', 'Obrázek potisku se nepodařilo načíst. Nahraj ho prosím znovu.')
  }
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

  const all = (action, args) => Promise.all(workers.map(w => w.call(action, args)))

  /** Rozda praci po kouscich tomu, kdo je zrovna volny. */
  const share = async (jobs, run) => {
    let next = 0
    await Promise.all(workers.map(async w => {
      while (next < jobs.length) await run(w, jobs[next++])
    }))
  }

  const image = async (request, scene, onProgress) => {
    const { width, spp } = QUALITY[scene.quality]
    const height = Math.round(width * 1.15)
    const light = LIGHTS[scene.light]
    await all('scene', { view: VIEWS.indexOf(request.camera.angle), width, height, zoom: scene.framing === 'detail' ? 2.2 : 1, light })
    const pixels = new Float32Array(width * height * CHANNELS)
    const bands = Array.from({ length: Math.ceil(height / BAND) }, (_, i) => i * BAND)
    let done = 0
    await share(bands, async (w, y0) => {
      const y1 = Math.min(height, y0 + BAND)
      pixels.set(await w.call('rows', { y0, y1, width, spp, seed: 1, channels: CHANNELS }), y0 * width * CHANNELS)
      onProgress?.(++done / bands.length * 0.95)
    })
    const out = new Uint8ClampedArray(width * height * 4)
    const step = Math.ceil(height / count)
    await share(Array.from({ length: Math.ceil(height / step) }, (_, i) => i * step), async (w, y0) => {
      const y1 = Math.min(height, y0 + step)
      const [a, b] = [Math.max(0, y0 - MARGIN), Math.min(height, y1 + MARGIN)]
      const part = pixels.slice(a * width * CHANNELS, b * width * CHANNELS)
      const rgba = await w.call('develop', { pixels: part, width, height: b - a, spp, exposure: light.exposure }, [part.buffer])
      out.set(rgba.subarray((y0 - a) * width * 4, (y1 - a) * width * 4), y0 * width * 4)
    })
    const canvas = new OffscreenCanvas(width, height)
    canvas.getContext('2d').putImageData(new ImageData(out, width, height), 0, 0)
    onProgress?.(1)
    return canvas.convertToBlob({ type: 'image/png' })
  }

  const run = async (request, { scene, onStatus, onProgress } = {}) => {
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
        look = readScene(scene)
      } catch (e) {
        throw new MockupError('invalid_request', e.message)
      }
      onStatus?.(result('running'))
      const prints = await Promise.all((request.prints ?? []).map(loadPrint))
      await all('paint', { garment: hex(request.garment.color), background: hex(look.background), prints })
      const urls = {}
      if (request.outputs.includes('image')) urls.imageUrl = URL.createObjectURL(await image(request, look, onProgress))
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

  return {
    threads: count,
    /** Pozadavky se pocitaji jeden po druhem. */
    render: (request, options) => {
      const job = queue.then(() => run(request, options))
      queue = job.catch(() => {})
      return job
    },
    stop: () => workers.forEach(w => w.stop()),
  }
}
