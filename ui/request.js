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
    if (!allowed.includes(key)) errors.push(`${where}: unexpected field "${key}"`)
  }
}

/** Vrátí seznam chyb; prázdný seznam znamená, že požadavek odpovídá schématu. */
export const checkRequest = request => {
  const errors = []
  if (!isObject(request)) return ['the request is not an object']
  onlyKeys(request, ['contractVersion', 'requestId', 'garment', 'prints', 'camera', 'outputs'], 'request', errors)

  if (request.contractVersion !== CONTRACT_VERSION) errors.push(`contractVersion must be ${CONTRACT_VERSION}`)
  if (typeof request.requestId !== 'string' || request.requestId.length < 1) errors.push('requestId is missing')

  const { garment } = request
  if (!isObject(garment)) errors.push('garment is missing')
  else {
    onlyKeys(garment, ['type', 'color'], 'garment', errors)
    if (!GARMENTS.includes(garment.type)) errors.push('unknown garment type')
    if (typeof garment.color !== 'string' || !COLOR.test(garment.color)) errors.push('color must be in #rrggbb format')
  }

  if (request.prints !== undefined) {
    if (!Array.isArray(request.prints)) errors.push('prints must be a list')
    else
      request.prints.forEach((print, i) => {
        const where = `print ${i + 1}`
        if (!isObject(print)) return errors.push(`${where}: not an object`)
        onlyKeys(print, ['imageUrl', 'placement', 'widthCm', 'offsetXCm', 'offsetYCm'], where, errors)
        if (typeof print.imageUrl !== 'string' || print.imageUrl.length < 1) errors.push(`${where}: image is missing`)
        if (!PLACEMENTS.includes(print.placement)) errors.push(`${where}: unknown print area`)
        if (!isNumber(print.widthCm) || print.widthCm <= 0) errors.push(`${where}: width must be greater than 0`)
        for (const key of ['offsetXCm', 'offsetYCm']) {
          if (print[key] !== undefined && !isNumber(print[key])) errors.push(`${where}: ${key} must be a number`)
        }
      })
  }

  const { camera } = request
  if (!isObject(camera)) errors.push('camera is missing')
  else {
    onlyKeys(camera, ['angle'], 'camera', errors)
    if (!ANGLES.includes(camera.angle)) errors.push('unknown camera angle')
  }

  const { outputs } = request
  if (!Array.isArray(outputs) || outputs.length < 1) errors.push('outputs must contain at least one item')
  else {
    if (new Set(outputs).size !== outputs.length) errors.push('outputs must not repeat')
    if (outputs.some(output => !OUTPUTS.includes(output))) errors.push('unknown output in outputs')
  }

  return errors
}
