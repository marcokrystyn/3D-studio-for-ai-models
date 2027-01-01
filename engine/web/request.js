// Kontrola pozadavku podle contract/mockup-request.schema.json (verze 0.1).
import { CUTS, FABRICS, FRAMINGS, RATIOS, SURFACE_COLORS, SURFACES, TECHNIQUES, TYPES } from './catalog.js'

export const VIEWS = ['front', 'back', 'left', 'right', 'three-quarter']
export const PLACES = ['front', 'back', 'left-sleeve', 'right-sleeve']
/** Hlavni svetlo: left = stupne doleva od kamery, up = nad vodorovnou, size = velikost zdroje. */
const light = o => ({ key: 1, fill: 1, top: 1, sky: 1, rim: 0, left: 75, up: 26, size: 1, ...o })
export const LIGHTS = {
  studio: light({}),
  soft: light({ key: 0.55, fill: 2.6, top: 1.3, sky: 1.5, left: 55, size: 1.5 }),
  dramatic: light({ key: 1.35, fill: 0.25, top: 0.8, sky: 0.45 }),
  raking: light({ fill: 0.4, top: 0.25, sky: 0.65, left: 82, up: 13, size: 0.7 }),
  overhead: light({ fill: 1.2, top: 1.6, left: 20, up: 62, size: 1.3 }),
  rim: light({ key: 0.5, fill: 0.4, sky: 0.5, rim: 1.6 }),
  sun: light({ fill: 0.5, top: 0.2, sky: 0.9, left: 58, up: 37, size: 0.15 }),
}
/** Sirka plati pro format 4:5, ostatni formaty maji stejny pocet pixelu. */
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

const OPTIONS = { type: TYPES, cut: CUTS, fabric: FABRICS, light: LIGHTS, surface: SURFACES, framing: FRAMINGS, ratio: RATIOS, quality: QUALITY }
const NAMES = {
  type: 'typ mockupu', cut: 'střih', fabric: 'látka', light: 'světlo', surface: 'podklad', framing: 'záběr', ratio: 'formát', quality: 'kvalita',
}
export const DEFAULTS = {
  type: 'ghost', cut: 'regular', fabric: 'jersey', technique: 'screen', light: 'studio', surface: 'smooth', framing: 'full',
  ratio: '4:5', quality: 'standard', allOver: false,
}

/**
 * Nastaveni sceny neni v kontraktu, proto ma vzdy rozumny zaklad.
 * `technique` je jedna pro vsechny potisky, nebo seznam ve stejnem poradi.
 */
export const readScene = (s = {}, angle = 'front') => {
  const bad = only(s, [...Object.keys(DEFAULTS), 'background'], 'scene')
  if (bad) throw new Error(bad)
  const scene = { ...DEFAULTS, ...Object.fromEntries(Object.entries(s).filter(e => e[1] !== undefined)) }
  for (const [key, list] of Object.entries(OPTIONS))
    if (!Object.hasOwn(list, scene[key])) throw new Error(`Neznámá hodnota, ${NAMES[key]}: ${scene[key]}`)
  for (const t of [scene.technique].flat())
    if (!Object.hasOwn(TECHNIQUES, t)) throw new Error(`Neznámá technika potisku: ${t}`)
  if (typeof scene.allOver !== 'boolean') throw new Error('allOver musí být true nebo false')
  scene.background ??= SURFACE_COLORS[scene.surface]
  if (!HEX.test(scene.background)) throw new Error('Barva pozadí musí být ve tvaru #rrggbb')
  if (scene.type === 'flat-lay' && !['front', 'back'].includes(angle))
    throw new Error('Položené tričko se fotí shora, jde jen předek nebo záda')
  return scene
}

/** Rozmer obrazku v pixelech. */
export const imageSize = ({ ratio, quality }) => {
  const { width } = QUALITY[quality]
  const area = width * width * 1.25
  return { width: Math.round(Math.sqrt(area * RATIOS[ratio])), height: Math.round(Math.sqrt(area / RATIOS[ratio])) }
}
