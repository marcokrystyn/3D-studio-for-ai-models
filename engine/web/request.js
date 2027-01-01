// Kontrola pozadavku podle contract/mockup-request.schema.json (verze 0.1).
export const VIEWS = ['front', 'back', 'left', 'right', 'three-quarter']
export const PLACES = ['front', 'back', 'left-sleeve', 'right-sleeve']
export const LIGHTS = {
  studio: { key: 1, fill: 1, top: 1, sky: 1, exposure: 1.2 },
  soft: { key: 0.55, fill: 2.6, top: 1.3, sky: 1.5, exposure: 1.3 },
  dramatic: { key: 1.35, fill: 0.25, top: 0.8, sky: 0.45, exposure: 1.3 },
}
export const QUALITY = {
  draft: { width: 480, spp: 6 },
  standard: { width: 1000, spp: 10 },
  high: { width: 1600, spp: 24 },
}
const HEX = /^#[0-9a-f]{6}$/i

const only = (object, keys, where) => {
  if (!object || typeof object !== 'object' || Array.isArray(object)) return `${where} musí být objekt`
  const extra = Object.keys(object).find(k => !keys.includes(k))
  return extra && `${where}: neznámé pole ${extra}`
}
const number = v => typeof v === 'number' && Number.isFinite(v)

/** Vrati popis chyby, nebo null. */
export const checkRequest = r => {
  const shape = only(r, ['contractVersion', 'requestId', 'garment', 'prints', 'camera', 'outputs'], 'Požadavek')
  if (shape) return shape
  if (r.contractVersion !== '0.1') return 'Engine umí kontrakt verze 0.1'
  if (typeof r.requestId !== 'string' || !r.requestId) return 'Chybí requestId'
  const garment = only(r.garment, ['type', 'color'], 'garment')
  if (garment) return garment
  if (r.garment.type === 'hoodie') return 'Mikinu engine zatím neumí, zkus tričko'
  if (r.garment.type !== 'tshirt') return 'Neznámý typ oblečení'
  if (!HEX.test(r.garment.color)) return 'Barva musí být ve tvaru #rrggbb'
  const camera = only(r.camera, ['angle'], 'camera')
  if (camera) return camera
  if (!VIEWS.includes(r.camera.angle)) return 'Neznámý úhel kamery'
  if (!Array.isArray(r.outputs) || !r.outputs.length || new Set(r.outputs).size !== r.outputs.length ||
    !r.outputs.every(o => o === 'image' || o === 'model')) return 'outputs smí obsahovat image a model'
  if (r.prints !== undefined && !Array.isArray(r.prints)) return 'prints musí být seznam'
  for (const p of r.prints ?? []) {
    const print = only(p, ['imageUrl', 'placement', 'widthCm', 'offsetXCm', 'offsetYCm'], 'Potisk')
    if (print) return print
    if (typeof p.imageUrl !== 'string' || !p.imageUrl) return 'Potisk nemá obrázek'
    if (!PLACES.includes(p.placement)) return 'Neznámé místo potisku'
    if (!number(p.widthCm) || p.widthCm <= 0) return 'Šířka potisku musí být kladná'
    if ([p.offsetXCm, p.offsetYCm].some(v => v !== undefined && !number(v))) return 'Posun potisku musí být číslo'
  }
  return null
}

/** Nastaveni sceny neni v kontraktu, proto ma vzdy rozumny zaklad. */
export const readScene = (s = {}) => {
  const bad = only(s, ['light', 'background', 'framing', 'quality'], 'scene')
  if (bad) throw new Error(bad)
  const scene = { light: 'studio', background: '#e6e6e6', framing: 'full', quality: 'standard', ...s }
  if (!Object.hasOwn(LIGHTS, scene.light)) throw new Error('Neznámé světlo')
  if (!Object.hasOwn(QUALITY, scene.quality)) throw new Error('Neznámá kvalita')
  if (!HEX.test(scene.background)) throw new Error('Barva pozadí musí být ve tvaru #rrggbb')
  if (!['full', 'detail'].includes(scene.framing)) throw new Error('Neznámý záběr')
  return scene
}
