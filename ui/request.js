// Sestavení a kontrola požadavku podle contract/mockup-request.schema.json (verze 0.1).
// Když se změní schéma, musí se změnit i tenhle soubor.

export const CONTRACT_VERSION = '0.1'

export const GARMENTS = ['tshirt', 'hoodie']
export const PLACEMENTS = ['front', 'back', 'left-sleeve', 'right-sleeve']
export const ANGLES = ['front', 'back', 'left', 'right', 'three-quarter']
export const OUTPUTS = ['image', 'model']

const COLOR = /^#[0-9a-fA-F]{6}$/

const newId = () =>
  globalThis.crypto?.randomUUID?.() ?? `ui-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`

/**
 * Z nastavení ve formuláři udělá požadavek pro engine.
 * print je null, nebo { imageUrl, placement, widthCm, offsetXCm, offsetYCm }.
 */
export const buildRequest = ({ garment, color, print, angle, outputs = ['image'] }) => {
  const request = {
    contractVersion: CONTRACT_VERSION,
    requestId: newId(),
    garment: { type: garment, color },
  }
  if (print) {
    request.prints = [
      {
        imageUrl: print.imageUrl,
        placement: print.placement,
        widthCm: print.widthCm,
        offsetXCm: print.offsetXCm,
        offsetYCm: print.offsetYCm,
      },
    ]
  }
  request.camera = { angle }
  request.outputs = [...outputs]
  return request
}

const isObject = value => typeof value === 'object' && value !== null && !Array.isArray(value)
const isNumber = value => typeof value === 'number' && Number.isFinite(value)

const onlyKeys = (value, allowed, where, errors) => {
  for (const key of Object.keys(value)) {
    if (!allowed.includes(key)) errors.push(`${where}: nepovolená položka „${key}“`)
  }
}

/** Vrátí seznam chyb; prázdný seznam znamená, že požadavek odpovídá schématu. */
export const checkRequest = request => {
  const errors = []
  if (!isObject(request)) return ['Požadavek není objekt.']
  onlyKeys(request, ['contractVersion', 'requestId', 'garment', 'prints', 'camera', 'outputs'], 'požadavek', errors)

  if (request.contractVersion !== CONTRACT_VERSION) errors.push(`contractVersion musí být ${CONTRACT_VERSION}`)
  if (typeof request.requestId !== 'string' || request.requestId.length < 1) errors.push('chybí requestId')

  const { garment } = request
  if (!isObject(garment)) errors.push('chybí garment')
  else {
    onlyKeys(garment, ['type', 'color'], 'garment', errors)
    if (!GARMENTS.includes(garment.type)) errors.push('neznámý typ oblečení')
    if (typeof garment.color !== 'string' || !COLOR.test(garment.color)) errors.push('barva musí být ve tvaru #rrggbb')
  }

  if (request.prints !== undefined) {
    if (!Array.isArray(request.prints)) errors.push('prints musí být seznam')
    else
      request.prints.forEach((print, i) => {
        const where = `potisk ${i + 1}`
        if (!isObject(print)) return errors.push(`${where}: není objekt`)
        onlyKeys(print, ['imageUrl', 'placement', 'widthCm', 'offsetXCm', 'offsetYCm'], where, errors)
        if (typeof print.imageUrl !== 'string' || print.imageUrl.length < 1) errors.push(`${where}: chybí obrázek`)
        if (!PLACEMENTS.includes(print.placement)) errors.push(`${where}: neznámé umístění`)
        if (!isNumber(print.widthCm) || print.widthCm <= 0) errors.push(`${where}: šířka musí být větší než 0`)
        for (const key of ['offsetXCm', 'offsetYCm']) {
          if (print[key] !== undefined && !isNumber(print[key])) errors.push(`${where}: ${key} musí být číslo`)
        }
      })
  }

  const { camera } = request
  if (!isObject(camera)) errors.push('chybí camera')
  else {
    onlyKeys(camera, ['angle'], 'camera', errors)
    if (!ANGLES.includes(camera.angle)) errors.push('neznámý úhel pohledu')
  }

  const { outputs } = request
  if (!Array.isArray(outputs) || outputs.length < 1) errors.push('outputs musí obsahovat aspoň jednu položku')
  else {
    if (new Set(outputs).size !== outputs.length) errors.push('outputs se nesmí opakovat')
    if (outputs.some(output => !OUTPUTS.includes(output))) errors.push('neznámý výstup v outputs')
  }

  return errors
}
