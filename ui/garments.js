// Kresba trička a mikiny v centimetrech, společná pro studio i landing page.
// x je doprava od středu, y dolů od výstřihu. Oblečení je kreslené jako na neviditelné
// figuríně: střih, žebrování, švy a prošití, a navrch světlo a stíny záhybů.
//
// Použití:
//   const garment = drawGarment(svg, { type, color, side })
//   placePrint(svg, { ... })   // potisk leží na látce
//   garment.shade()            // světlo a záhyby přes látku i potisk

export const SVG_NS = 'http://www.w3.org/2000/svg'

/** Výřez, do kterého se vejde tričko i mikina včetně kapuce. */
export const VIEW = { x: -46, y: -16, w: 92, h: 92 }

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
  return light > 0.55 ? 'rgba(0,0,0,.32)' : 'rgba(255,255,255,.2)'
}

/* ---------- Pomocné funkce pro tvary ---------- */

// Zrcadlí cestu kolem svislé osy. Cesty používají jen absolutní M, L, Q, C a Z,
// takže každé sudé číslo je x.
const mirror = d => {
  let i = 0
  return d.replace(/-?\d*\.?\d+/g, n => (i++ % 2 === 0 ? String(-parseFloat(n)) : n))
}
const both = d => [d, mirror(d)]

// Svislé žebrování mezi horní a dolní hranou (funkce x → y).
const ribLines = (x0, x1, top, bottom, step, squeeze = 1) => {
  let d = ''
  for (let x = x0 + step / 2; x < x1; x += step) {
    d += `M ${x.toFixed(2)} ${(top(x) + 0.3).toFixed(2)} L ${(x * squeeze).toFixed(2)} ${(bottom(x) - 0.2).toFixed(2)} `
  }
  return d.trim()
}

// Žebrování manžety: čáry mezi dvěma úsečkami (a0→a1 nahoře, b0→b1 dole).
const cuffLines = ([a0, a1], [b0, b1], count) => {
  let d = ''
  for (let i = 1; i < count; i++) {
    const k = i / count
    const top = [a0[0] + (a1[0] - a0[0]) * k, a0[1] + (a1[1] - a0[1]) * k]
    const bottom = [b0[0] + (b1[0] - b0[0]) * k, b0[1] + (b1[1] - b0[1]) * k]
    d += `M ${top[0].toFixed(2)} ${(top[1] + 0.3).toFixed(2)} L ${bottom[0].toFixed(2)} ${(bottom[1] - 0.3).toFixed(2)} `
  }
  return d.trim()
}

/* ---------- Tričko ---------- */

const TEE_SIDES = (neck) => `M -8.5 0.6
  Q 0 ${neck} 8.5 0.6
  C 12 1.6 17 2.6 21 3.6
  C 27 6 32 10.5 36.6 15.8
  L 30.2 26.4
  C 28.6 25 27 23.6 25.6 22.6
  C 25.9 38 26.2 55 26.8 71.2
  Q 0 73.4 -26.8 71.2
  C -26.2 55 -25.9 38 -25.6 22.6
  C -27 23.6 -28.6 25 -30.2 26.4
  L -36.6 15.8
  C -32 10.5 -27 6 -21 3.6
  C -17 2.6 -12 1.6 -8.5 0.6 Z`

const TEE_COMMON_SEAMS = [
  ...both('M 21 3.6 C 22.6 9.5 24 16 25.6 22.6'), // průramek
]
const TEE_STITCHES = [
  ...both('M 34.9 14.8 L 28.6 25.4'), // lem rukávu
  'M -26.7 69.1 Q 0 71.3 26.7 69.1', // dolní lem
]
const TEE_SHADOWS = [
  // [cesta, krytí, šířka, rozostření, barva]
  ...both('M 25.2 23.5 Q 20 27 16 33').map(d => [d, 0.24, 1.6, 'soft']),
  ...both('M 25 27.5 Q 21.5 31 19.5 36').map(d => [d, 0.14, 1.2, 'soft']),
  ...both('M 25.8 22.4 Q 28 24.3 30.2 26.2').map(d => [d, 0.32, 2.2, 'wide']),
  ['M -11 52 Q -10 62 -12 70.5', 0.16, 1.4, 'soft'],
  ['M 10 48 Q 12 60 11 70.5', 0.14, 1.2, 'soft'],
  ['M -2 58 Q -1 65 -2.5 71', 0.08, 1, 'soft'],
  ['M -26.5 70.6 Q 0 72.8 26.5 70.6', 0.3, 1.2, 'soft'],
  ...both('M 26.2 24 C 26.4 40 26.6 56 27 70').map(d => [d, 0.24, 4, 'huge']),
  // odlesky (světlo zleva shora)
  ['M -22 5 Q -29 8.5 -34.5 14', 0.16, 2, 'soft', '#fff'],
  ['M 22 5 Q 29 8.5 34.5 14', 0.07, 2, 'soft', '#fff'],
  ['M -13 16 Q -14 30 -12 46', 0.05, 12, 'huge', '#fff'],
  ['M 9 18 Q 8 30 10 42', 0.035, 8, 'huge', '#fff'],
]

const TEE = {
  front: {
    layers: [
      // Zadní část límce a vnitřek trika, vidět skrz výstřih.
      { d: 'M -8.5 0.6 Q 0 -0.6 8.5 0.6 Q 0 2.4 -8.5 0.6 Z', kind: 'band' },
      { d: 'M -8.5 0.6 Q 0 2.4 8.5 0.6 Q 0 9.2 -8.5 0.6 Z', kind: 'inner' },
      { d: TEE_SIDES(9.2), kind: 'body' },
      // Žebrovaný lem výstřihu.
      { d: 'M -8.5 0.6 Q 0 9.2 8.5 0.6 L 10.2 1.05 Q 0 11.6 -10.2 1.05 Z', kind: 'band' },
      { d: 'M -10.2 1.05 Q 0 11.6 10.2 1.05', kind: 'seam' },
      ...TEE_COMMON_SEAMS.map(d => ({ d, kind: 'seam' })),
      ...TEE_STITCHES.map(d => ({ d, kind: 'stitch' })),
    ],
    shadows: [['M -9.5 2 Q 0 12.6 9.5 2', 0.34, 1, 'soft'], ...TEE_SHADOWS],
  },
  back: {
    layers: [
      { d: TEE_SIDES(2.6), kind: 'body' },
      { d: 'M -8.5 0.6 Q 0 2.6 8.5 0.6 L 9.6 1 Q 0 4.2 -9.6 1 Z', kind: 'band' },
      { d: 'M -9.6 1 Q 0 4.2 9.6 1', kind: 'seam' },
      ...TEE_COMMON_SEAMS.map(d => ({ d, kind: 'seam' })),
      ...TEE_STITCHES.map(d => ({ d, kind: 'stitch' })),
    ],
    shadows: [
      ['M -9.5 1.6 Q 0 5.6 9.5 1.6', 0.22, 0.8, 'soft'],
      ...both('M 12 12 Q 6 16 2 24').map(d => [d, 0.08, 2, 'wide']),
      ...TEE_SHADOWS,
    ],
  },
}

/* ---------- Mikina ---------- */

const HOODIE_BODY = neck => `M -8 2.2
  Q 0 ${neck} 8 2.2
  C 13 2.8 18 3.6 22.5 5
  C 29 9 33.5 24 36.5 40
  C 37.6 45.5 38.6 50.5 39.4 56
  L 40.2 62.6
  Q 37.1 63.7 34 63
  L 33.6 56.6
  C 32 44 29.6 32 27.6 24
  C 27.8 40 27.9 54 27.6 63.2
  L 26.4 69.8
  Q 0 71 -26.4 69.8
  L -27.6 63.2
  C -27.9 54 -27.8 40 -27.6 24
  C -29.6 32 -32 44 -33.6 56.6
  L -34 63
  Q -37.1 63.7 -40.2 62.6
  L -39.4 56
  C -38.6 50.5 -37.6 45.5 -36.5 40
  C -33.5 24 -29 9 -22.5 5
  C -18 3.6 -13 2.8 -8 2.2 Z`

const waistTop = x => 63.2 + 0.7 * (1 - (x / 27.6) ** 2)
const waistBottom = x => 69.8 + 0.6 * (1 - (x / 26.4) ** 2)
const CUFF_TOP = [[33.6, 56.6], [39.4, 56]]
const CUFF_BOTTOM = [[34, 63], [40.2, 62.6]]

const HOODIE_COMMON = [
  ...both('M 22.5 5 C 24.6 11 26.4 17.5 27.6 24').map(d => ({ d, kind: 'seam' })), // průramek
  { d: 'M -27.6 63.2 Q 0 64.6 27.6 63.2', kind: 'seam' }, // pas
  { d: ribLines(-27.4, 27.4, waistTop, waistBottom, 1.1, 0.957), kind: 'rib' },
  ...both('M 33.6 56.6 L 39.4 56').map(d => ({ d, kind: 'seam' })), // manžeta
  ...both(cuffLines(CUFF_TOP, CUFF_BOTTOM, 7)).map(d => ({ d, kind: 'rib' })),
]

const HOODIE_SHADOWS = [
  ...both('M 31 36 Q 33.5 37 35.6 39').map(d => [d, 0.26, 0.9, 'soft']), // loket
  ...both('M 31.8 40.5 Q 34.2 41.2 36.6 43.6').map(d => [d, 0.2, 0.8, 'soft']),
  ...both('M 32.4 45 Q 34.8 45.8 37.4 48').map(d => [d, 0.16, 0.8, 'soft']),
  ...both('M 27.4 25 C 27.8 38 27.9 50 27.6 62').map(d => [d, 0.3, 4, 'huge']),
  ...both('M 33.8 56.9 L 39.4 56.3').map(d => [d, 0.3, 0.8, 'soft']),
  ['M -27.4 63.6 Q 0 65 27.4 63.6', 0.28, 0.9, 'soft'],
  ['M -26.2 69.6 Q 0 70.8 26.2 69.6', 0.3, 1, 'soft'],
  ['M -8 30 Q -9 38 -7.5 44', 0.08, 1.5, 'soft'],
  ['M 13 24 Q 15 34 14 44', 0.1, 1.4, 'soft'],
  ['M -23.5 6 C -29 11 -32.6 24 -35 38', 0.16, 2.2, 'soft', '#fff'],
  ['M 23.5 6 C 29 11 32.6 24 35 38', 0.07, 2.2, 'soft', '#fff'],
  ['M -13 16 Q -14 28 -12 40', 0.07, 10, 'huge', '#fff'],
  ['M 9 18 Q 8 28 10 38', 0.035, 8, 'huge', '#fff'],
]

const HOODIE = {
  front: {
    layers: [
      // Kapuce za krkem a její tmavý vnitřek.
      { d: 'M -12.5 4 C -16.5 -3 -13.5 -13.8 0 -14.6 C 13.5 -13.8 16.5 -3 12.5 4 Z', kind: 'body' },
      { d: 'M -9.4 4 C -11.4 -2.6 -8.4 -11.2 0 -11.8 C 8.4 -11.2 11.4 -2.6 9.4 4 C 6 7.6 -6 7.6 -9.4 4 Z', kind: 'inner' },
      { d: 'M -10.6 4 C -12.8 -3 -9.5 -12.5 0 -13.1 C 9.5 -12.5 12.8 -3 10.6 4', kind: 'stitch' },
      { d: HOODIE_BODY(9), kind: 'body' },
      // Překřížení okrajů kapuce pod krkem.
      ...both('M 9 4.6 Q 4 7.6 -0.8 9.8').map(d => ({ d, kind: 'seam' })),
      // Klokaní kapsa.
      { d: 'M -11 45 L 11 45 C 14 48 17 51.5 18.8 55.5 L 19.2 63.1 L -19.2 63.1 L -18.8 55.5 C -17 51.5 -14 48 -11 45 Z', kind: 'band' },
      { d: 'M -10.6 45.8 L 10.6 45.8', kind: 'stitch' },
      ...both('M 11.6 45.6 C 14.4 48.6 17 51.9 18.2 55.4').map(d => ({ d, kind: 'stitch' })),
      ...HOODIE_COMMON,
      // Šňůrky s kovovými průchodkami.
      { d: 'M -3.4 8.2 C -3.6 12 -4.2 16 -3.9 20.5', kind: 'cord' },
      { d: 'M 3.4 8.2 C 3.7 12.5 3.2 16.5 3.6 21.2', kind: 'cord' },
      { d: 'M -3.9 20.5 L -3.86 22.1', kind: 'tip' },
      { d: 'M 3.6 21.2 L 3.62 22.8', kind: 'tip' },
      { cx: -3.4, cy: 8.2, kind: 'eyelet' },
      { cx: 3.4, cy: 8.2, kind: 'eyelet' },
    ],
    shadows: [
      ['M -8 -2 C -7 -9 7 -9 8 -2', 0.32, 2, 'wide'],
      ['M -12.5 -2 C -12.5 -9 -7 -13 0 -13.6', 0.14, 1.6, 'soft', '#fff'],
      ['M -13 5.5 Q 0 12 13 5.5', 0.28, 2, 'wide'],
      ...both('M 11.4 45.6 C 14.2 48.6 16.8 52 18.4 55.6').map(d => [d, 0.42, 0.9, 'soft']),
      ['M -11 45.8 L 11 45.8', 0.2, 0.8, 'soft'],
      ...HOODIE_SHADOWS,
    ],
  },
  back: {
    layers: [
      { d: HOODIE_BODY(3.2), kind: 'body' },
      ...HOODIE_COMMON,
      // Stín pod kapucí, která leží na zádech.
      { d: 'M -12 6 C -11 14 -6 20 0 21.5 C 6 20 11 14 12 6', kind: 'cast' },
      { d: 'M -12.2 3.2 C -16 -4 -12.8 -14 0 -14.6 C 12.8 -14 16 -4 12.2 3.2 C 11.4 11.5 6.5 17.6 0 19 C -6.5 17.6 -11.4 11.5 -12.2 3.2 Z', kind: 'body' },
      { d: 'M 0 -14.6 C 0.3 -4 0.2 8 0 19', kind: 'seam' },
      { d: 'M -11 3.4 C -10.2 11 -5.8 16.6 0 17.9 C 5.8 16.6 10.2 11 11 3.4', kind: 'stitch' },
    ],
    shadows: [
      ['M -12 -3 C -12 -10 -6.5 -13.6 0 -14', 0.14, 1.6, 'soft', '#fff'],
      ['M 0 -12 C 0.3 -2 0.2 8 0 17', 0.12, 1.4, 'soft'],
      ...both('M 12 22 Q 7 26 3 32').map(d => [d, 0.08, 2, 'wide']),
      ...HOODIE_SHADOWS,
    ],
  },
}

const SHAPES = { tshirt: TEE, hoodie: HOODIE }

/** Středy míst pro potisk v cm. */
export const GARMENTS = {
  tshirt: { anchors: { front: [0, 21], back: [0, 21], 'left-sleeve': [30, 17.5], 'right-sleeve': [-30, 17.5] } },
  hoodie: { anchors: { front: [0, 28], back: [0, 31], 'left-sleeve': [31.5, 28], 'right-sleeve': [-31.5, 28] } },
}

/* ---------- Kreslení ---------- */

let uid = 0

/**
 * Nakreslí oblečení do parent. side je 'front' nebo 'back'.
 * Vrátí { root, shade }; shade() přidá světlo a záhyby a volá se až po potisku.
 */
export const drawGarment = (parent, { type, color, side = 'front' }) => {
  const id = `garment-${++uid}`
  const spec = SHAPES[type][side]
  const line = lineFor(color)
  const root = el('g', { class: 'garment-root' }, parent)
  const defs = el('defs', {}, root)

  // Obrys celého oblečení pro ořez světla a stínů.
  const clip = el('clipPath', { id: `${id}-clip` }, defs)
  for (const layer of spec.layers) if (layer.kind === 'body') el('path', { d: layer.d }, clip)

  for (const [name, sd] of [['soft', 0.9], ['wide', 2.2], ['huge', 3.6]]) {
    const filter = el('filter', { id: `${id}-${name}`, filterUnits: 'userSpaceOnUse', x: VIEW.x, y: VIEW.y, width: VIEW.w, height: VIEW.h }, defs)
    el('feGaussianBlur', { stdDeviation: sd }, filter)
  }

  // Světlo zleva shora a ztmavení k bokům.
  const light = el('linearGradient', { id: `${id}-light`, x1: 0, y1: 0, x2: 0.35, y2: 1 }, defs)
  el('stop', { offset: 0, 'stop-color': '#fff', 'stop-opacity': 0.14 }, light)
  el('stop', { offset: 0.45, 'stop-color': '#fff', 'stop-opacity': 0 }, light)
  el('stop', { offset: 1, 'stop-color': '#000', 'stop-opacity': 0.32 }, light)
  const sides = el('linearGradient', { id: `${id}-sides`, x1: 0, y1: 0, x2: 1, y2: 0 }, defs)
  // Přes celou šířku výřezu: ztmavení kolem boků trupu (x ≈ ±27 cm) plynule dozní na obě strany.
  for (const [offset, opacity] of [[0.12, 0], [0.2, 0.28], [0.34, 0], [0.66, 0], [0.8, 0.28], [0.88, 0]]) {
    el('stop', { offset, 'stop-color': '#000', 'stop-opacity': opacity }, sides)
  }

  // Jemná textura úpletu: šum převedený na šedou, přes látku v režimu soft-light.
  const knit = el('filter', { id: `${id}-knit`, x: 0, y: 0, width: '100%', height: '100%' }, defs)
  el('feTurbulence', { type: 'fractalNoise', baseFrequency: 2.4, numOctaves: 2, seed: 7 }, knit)
  el('feColorMatrix', { type: 'saturate', values: 0 }, knit)

  const fabric = d => {
    const node = el('path', { d, class: 'garment-fill' }, root)
    node.style.fill = color
    return node
  }
  const stroked = (d, cls, attrs) => {
    const node = el('path', { d, fill: 'none', class: cls, ...attrs }, root)
    node.style.stroke = line
    return node
  }

  for (const layer of spec.layers) {
    switch (layer.kind) {
      case 'body':
        fabric(layer.d).setAttribute('stroke', 'rgba(0,0,0,.45)')
        root.lastChild.setAttribute('stroke-width', 0.25)
        root.lastChild.setAttribute('stroke-linejoin', 'round')
        break
      case 'band':
        fabric(layer.d)
        stroked(layer.d, 'garment-line', { 'stroke-width': 0.22, 'stroke-linejoin': 'round' })
        break
      case 'inner':
        fabric(layer.d)
        el('path', { d: layer.d, fill: '#000', 'fill-opacity': 0.5 }, root)
        break
      case 'seam':
        stroked(layer.d, 'garment-line', { 'stroke-width': 0.22, 'stroke-linecap': 'round' })
        break
      case 'stitch':
        stroked(layer.d, 'garment-line', { 'stroke-width': 0.16, 'stroke-dasharray': '0.55 0.4', 'stroke-linecap': 'round' })
        break
      case 'rib':
        stroked(layer.d, 'garment-line', { 'stroke-width': 0.12, opacity: 0.8 })
        break
      case 'cast':
        el('path', { d: layer.d, fill: 'none', stroke: '#000', 'stroke-opacity': 0.35, 'stroke-width': 1.8, filter: `url(#${id}-wide)` }, root)
        break
      case 'cord': {
        el('path', { d: layer.d, fill: 'none', stroke: 'rgba(0,0,0,.45)', 'stroke-width': 0.95, 'stroke-linecap': 'round' }, root)
        const cord = el('path', { d: layer.d, fill: 'none', class: 'garment-cord', 'stroke-width': 0.62, 'stroke-linecap': 'round' }, root)
        cord.style.stroke = color
        // Odlesk na šňůrce, aby byla vidět i na tmavé mikině.
        el('path', { d: layer.d, fill: 'none', stroke: '#fff', 'stroke-opacity': 0.28, 'stroke-width': 0.2, 'stroke-linecap': 'round', transform: 'translate(-0.12 0)' }, root)
        break
      }
      case 'tip':
        el('path', { d: layer.d, fill: 'none', stroke: '#c9ccd4', 'stroke-width': 0.75, 'stroke-linecap': 'round' }, root)
        break
      case 'eyelet':
        el('circle', { cx: layer.cx, cy: layer.cy, r: 0.55, fill: '#c9ccd4', stroke: 'rgba(0,0,0,.45)', 'stroke-width': 0.15 }, root)
        el('circle', { cx: layer.cx, cy: layer.cy, r: 0.22, fill: '#2a2c33' }, root)
        break
    }
  }

  const shade = () => {
    const group = el('g', { class: 'garment-shade', 'clip-path': `url(#${id}-clip)`, 'pointer-events': 'none' }, parent)
    el('rect', { x: VIEW.x, y: VIEW.y, width: VIEW.w, height: VIEW.h, fill: `url(#${id}-light)` }, group)
    el('rect', { x: VIEW.x, y: VIEW.y, width: VIEW.w, height: VIEW.h, fill: `url(#${id}-sides)` }, group)
    el('rect', { x: VIEW.x, y: VIEW.y, width: VIEW.w, height: VIEW.h, filter: `url(#${id}-knit)`, opacity: 0.1, style: 'mix-blend-mode: soft-light' }, group)
    // Jedna skupina na každé rozostření: filtr běží třikrát, ne pro každou čáru zvlášť.
    const layers = Object.fromEntries(['soft', 'wide', 'huge'].map(name => [name, el('g', { filter: `url(#${id}-${name})` }, group)]))
    const stroke = (d, opacity, width, blur, tint) =>
      el('path', { d, fill: 'none', stroke: tint, 'stroke-opacity': opacity, 'stroke-width': width, 'stroke-linecap': 'round' }, layers[blur])
    for (const [d, opacity, width, blur, tint = '#000'] of spec.shadows) stroke(d, opacity, width, blur, tint)
    // Kontrové světlo po obrysu: tmavé oblečení se neztratí na tmavém pozadí.
    for (const layer of spec.layers) if (layer.kind === 'body') stroke(layer.d, 0.14, 0.9, 'soft', '#fff')
    return group
  }

  return { root, shade }
}

/** Změní barvu už nakresleného oblečení; v CSS se změna může plynule přelít. */
export const recolor = (root, color) => {
  const line = lineFor(color)
  root.querySelectorAll('.garment-fill').forEach(node => (node.style.fill = color))
  root.querySelectorAll('.garment-cord').forEach(node => (node.style.stroke = color))
  root.querySelectorAll('.garment-line').forEach(node => (node.style.stroke = line))
}

/**
 * Umístí obrázek potisku podle centimetrů od středu zvoleného místa.
 * aspect je výška / šířka obrázku. Vrací rámeček potisku { x, y, width, height }.
 */
export const placePrint = (parent, { type, placement, href, widthCm, aspect, offsetXCm = 0, offsetYCm = 0 }) => {
  const [ax, ay] = GARMENTS[type].anchors[placement]
  const w = Number.isFinite(widthCm) && widthCm > 0 ? widthCm : 0
  const h = w * aspect
  const cx = ax + (Number.isFinite(offsetXCm) ? offsetXCm : 0)
  const cy = ay + (Number.isFinite(offsetYCm) ? offsetYCm : 0)
  const box = { x: cx - w / 2, y: cy - h / 2, width: w, height: h }
  const group = el('g', { class: 'print' }, parent)
  // Potisk je vsáklý do látky: lehce průsvitný, aby prosvítala textura a stíny.
  el('image', { href, ...box, preserveAspectRatio: 'none', opacity: 0.96 }, group)
  return box
}

/** Přerušovaný rámeček kolem potisku (jen ve studiu, pro kontrolu rozměrů). */
export const drawPrintFrame = (parent, box) => el('rect', { ...box, class: 'print-frame' }, parent)
