// Obrysy oblečení v centimetrech, společné pro studio i landing page.
// x je doprava od středu, y dolů od výstřihu.

export const SVG_NS = 'http://www.w3.org/2000/svg'

export const GARMENTS = {
  tshirt: {
    front: 'M -9 0 Q 0 8 9 0 L 20 3 L 36 16 L 30 27 L 26 23 L 26 72 L -26 72 L -26 23 L -30 27 L -36 16 L -20 3 Z',
    back: 'M -9 0 Q 0 2.5 9 0 L 20 3 L 36 16 L 30 27 L 26 23 L 26 72 L -26 72 L -26 23 L -30 27 L -36 16 L -20 3 Z',
    anchors: { front: [0, 21], back: [0, 23], 'left-sleeve': [29.5, 16.5], 'right-sleeve': [-29.5, 16.5] },
  },
  hoodie: {
    front: 'M -8 1 Q 0 8 8 1 L 21 4 L 41 50 L 34 53 L 27 24 L 27 70 L -27 70 L -27 24 L -34 53 L -41 50 L -21 4 Z',
    back: 'M -8 1 Q 0 3 8 1 L 21 4 L 41 50 L 34 53 L 27 24 L 27 70 L -27 70 L -27 24 L -34 53 L -41 50 L -21 4 Z',
    anchors: { front: [0, 24], back: [0, 28], 'left-sleeve': [28, 15], 'right-sleeve': [-28, 15] },
    frontDetails: [
      'M -13 3 Q -15 -11 0 -13 Q 15 -11 13 3 Q 8 -3 0 -3 Q -8 -3 -13 3 Z',
      'M -16 47 L 16 47 L 19 62 L -19 62 Z',
    ],
    backDetails: ['M -12 3 Q -14 -10 0 -12 Q 14 -10 12 3 Q 12 15 0 17 Q -12 15 -12 3 Z'],
    frontLines: ['M -4 5 L -5 17', 'M 4 5 L 5 17', 'M -27 66 L 27 66', 'M 38 45 L 31.5 48', 'M -38 45 L -31.5 48'],
    backLines: ['M -27 66 L 27 66', 'M 38 45 L 31.5 48', 'M -38 45 L -31.5 48'],
  },
}

/** Výřez, do kterého se vejde tričko i mikina včetně kapuce. */
export const VIEW = { x: -46, y: -15, w: 92, h: 92 }

export const el = (name, attrs = {}, parent) => {
  const node = document.createElementNS(SVG_NS, name)
  for (const [key, value] of Object.entries(attrs)) node.setAttribute(key, value)
  parent?.appendChild(node)
  return node
}

/** Linka švů: tmavá na světlém oblečení, světlá na tmavém. */
export const lineFor = hex => {
  const [r, g, b] = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255)
  const light = 0.2126 * r + 0.7152 * g + 0.0722 * b
  return light > 0.55 ? 'rgba(0,0,0,.28)' : 'rgba(255,255,255,.22)'
}

/** Nakreslí oblečení do parent. side je 'front' nebo 'back'. */
export const drawGarment = (parent, { type, color, side = 'front' }) => {
  const shape = GARMENTS[type]
  const stroke = lineFor(color)
  const body = el('g', { class: 'garment' }, parent)
  const fill = node => {
    node.classList.add('garment-fill')
    node.style.fill = color
    return node
  }
  fill(el('path', { d: shape[side], stroke: 'rgba(0,0,0,.35)', 'stroke-width': 0.35, 'stroke-linejoin': 'round' }, body))
  for (const d of shape[`${side}Details`] ?? []) {
    const node = fill(el('path', { d, 'stroke-width': 0.35, 'stroke-linejoin': 'round', class: 'garment-line' }, body))
    node.style.stroke = stroke
  }
  for (const d of shape[`${side}Lines`] ?? []) {
    const node = el('path', { d, fill: 'none', 'stroke-width': 0.35, 'stroke-linecap': 'round', class: 'garment-line' }, body)
    node.style.stroke = stroke
  }
  return body
}

/** Změní barvu už nakresleného oblečení; v CSS se změna může plynule přelít. */
export const recolor = (root, color) => {
  const stroke = lineFor(color)
  root.querySelectorAll('.garment-fill').forEach(node => (node.style.fill = color))
  root.querySelectorAll('.garment-line').forEach(node => (node.style.stroke = stroke))
}

/**
 * Umístí obrázek potisku podle centimetrů od středu zvoleného místa.
 * aspect je výška / šířka obrázku. Vrací skupinu s obrázkem (a rámečkem, když frame).
 */
export const placePrint = (parent, { type, placement, href, widthCm, aspect, offsetXCm = 0, offsetYCm = 0, frame = false }) => {
  const [ax, ay] = GARMENTS[type].anchors[placement]
  const w = Number.isFinite(widthCm) && widthCm > 0 ? widthCm : 0
  const h = w * aspect
  const cx = ax + (Number.isFinite(offsetXCm) ? offsetXCm : 0)
  const cy = ay + (Number.isFinite(offsetYCm) ? offsetYCm : 0)
  const group = el('g', { class: 'print' }, parent)
  el('image', { href, x: cx - w / 2, y: cy - h / 2, width: w, height: h, preserveAspectRatio: 'none' }, group)
  if (frame) el('rect', { x: cx - w / 2, y: cy - h / 2, width: w, height: h, class: 'print-frame' }, group)
  return group
}
