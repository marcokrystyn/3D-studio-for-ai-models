// Kontrola proti zadani: velikost a misto potisku, barva, prepaly, kontrast.
import { SIZES, SLEEVE_CENTER } from './catalog.js'

const round = v => Math.round(v * 10) / 10
const cm = v => `${String(round(v)).replace('.', ',')} cm`
const PLACE = { front: 'na předku', back: 'na zádech', 'left-sleeve': 'na levém rukávu', 'right-sleeve': 'na pravém rukávu' }
const SEEN = {
  front: ['front', 'three-quarter'], back: ['back'],
  'left-sleeve': ['left', 'three-quarter', 'front', 'back'], 'right-sleeve': ['right', 'front', 'back'],
}

/** Plocha, kam se da tisknout: sirka od osy a horni a dolni mez od stredu mista. */
const area = (placement, cut) => {
  const s = SIZES[cut]
  if (placement === 'front' || placement === 'back') {
    const center = placement === 'front' ? s.frontCenter : s.backCenter
    const neck = placement === 'front' ? s.neckFront : s.neckBack
    return { half: Math.min(s.chest, s.shoulders) / 2 - 2.5, top: neck + 2 - center, bottom: s.length - 4.5 - center }
  }
  return { half: s.cuff / 2 - 2.5, top: 2.5 - SLEEVE_CENTER, bottom: s.sleeve - 4 - SLEEVE_CENTER }
}

/**
 * Posune nebo zmensi potisk tak, aby nelezl do svu, limce a lemu.
 * `ratio` je vyska obrazku deleno sirka. Vrati novy potisk a popis zmeny, nebo null.
 */
export const fitPrint = (print, ratio, cut) => {
  const a = area(print.placement, cut)
  const width = Math.min(print.widthCm, a.half * 2, (a.bottom - a.top) / ratio)
  const tall = width * ratio
  const clamp = (v, lo, hi) => Math.min(Math.max(v, lo), hi)
  const x = clamp(print.offsetXCm ?? 0, width / 2 - a.half, a.half - width / 2)
  const y = clamp(print.offsetYCm ?? 0, a.top + tall / 2, a.bottom - tall / 2)
  const moved = Math.abs(x - (print.offsetXCm ?? 0)) > 0.05 || Math.abs(y - (print.offsetYCm ?? 0)) > 0.05
  const shrunk = print.widthCm - width > 0.05
  if (!moved && !shrunk) return { print, change: null }
  const what = [shrunk && `zmenšen z ${cm(print.widthCm)} na ${cm(width)}`, moved && 'posunut'].filter(Boolean).join(' a ')
  return {
    print: { ...print, widthCm: Math.floor(width * 10) / 10, offsetXCm: round(x), offsetYCm: round(y) },
    change: `Potisk ${PLACE[print.placement]} ${what}, aby nezasahoval do švů, límce ani lemu.`,
  }
}

const item = (name, ok, text) => ({ name, ok, text })

/**
 * Kontroly, na ktere staci zadani. `images` ma na stejnem miste width a height
 * potisku. Potisk mimo zaber vadi, jen kdyz zadny jiny videt neni a nejde o sadu.
 */
export const checkPrints = (request, scene, images, inSet = false) => (request.prints ?? []).flatMap((p, i, list) => {
  if (scene.allOver) return []
  const visible = p => SEEN[p.placement].includes(request.camera.angle)
  const { width, height } = images[i]
  const where = PLACE[p.placement]
  const { change } = fitPrint(p, height / width, scene.cut)
  const sharp = width / p.widthCm
  return [
    item('Umístění', !change, change ? `Potisk ${where} zasahuje do švu, límce nebo lemu.` : `Potisk ${where} leží na volné ploše.`),
    ...(visible(p) ? [item('Viditelnost', true, `Potisk ${where} je v záběru.`)]
      : inSet || list.some(visible) ? [] : [item('Viditelnost', false, `Potisk ${where} není z tohoto úhlu vidět.`)]),
    item('Ostrost potisku', sharp >= 25, `Obrázek má ${Math.round(sharp)} px na centimetr${sharp < 25 ? ', v tisku bude rozmazaný' : ''}.`),
  ]
})

const lab = ([r, g, b]) => {
  const f = t => (t > 0.008856 ? Math.cbrt(t) : 7.787 * t + 16 / 116)
  const [x, y, z] = [
    f((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.9505), f(0.2126 * r + 0.7152 * g + 0.0722 * b), f((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.089),
  ]
  return [116 * y - 16, 500 * (x - y), 200 * (y - z)]
}
const linear = v => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
export const hexToLinear = hex => [1, 3, 5].map(i => linear(parseInt(hex.slice(i, i + 2), 16) / 255))
const distance = (a, b) => Math.hypot(...lab(a).map((v, i) => v - lab(b)[i]))

const CLOTH = 10
const WHITEST = 0.84 // nejvyssi odrazivost latky v enginu
const brightness = ([r, g, b]) => 0.2126 * r + 0.7152 * g + 0.0722 * b

/**
 * Expozice, pri ktere ma osvetlena cast latky presne zadanou barvu. Diky ni
 * sedi odstin pri kazdem svetle a cela sada uhlu se vyvola stejne.
 */
export const exposure = (pixels, channels, color) => {
  const light = []
  for (let i = 0; i < pixels.length; i += channels * 3)
    if (pixels[i + CLOTH] > 0.99)
      light.push((pixels[i] + pixels[i + 1] + pixels[i + 2]) / Math.max(0.01, pixels[i + 3] + pixels[i + 4] + pixels[i + 5]))
  if (!light.length) return 1.2
  light.sort((a, b) => a - b)
  const lit = light.slice(Math.floor(light.length * 0.45), Math.floor(light.length * 0.85) + 1)
  // Engine drzi odrazivost latky pod 0,84. Cista bila proto potrebuje trochu vic svetla.
  const white = Math.min(1.03, Math.max(1, brightness(hexToLinear(color)) / WHITEST))
  return Math.min(6, Math.max(0.3, white * lit.length / lit.reduce((a, b) => a + b)))
}

/** Kontroly na hotovem obrazku. `pixels` jsou data enginu, `rgba` vyvolany obraz. */
export const checkImage = ({ pixels, rgba, channels, request, scene, pixelCm }) => {
  const want = hexToLinear(request.garment.color)
  const cloth = []
  let burnt = 0
  let all = 0
  for (let i = 0; i < rgba.length; i += 12) {
    const p = (i / 4) * channels
    if (pixels[p + CLOTH] < 0.99) continue
    all++
    if (rgba[i] > 253 && rgba[i + 1] > 253 && rgba[i + 2] > 253) burnt++
    // Cista latka bez potisku ma barvu povrchu blizko zadani.
    const surface = [pixels[p + 3], pixels[p + 4], pixels[p + 5]]
    if (distance(surface, want) < 14) cloth.push([rgba[i], rgba[i + 1], rgba[i + 2]].map(v => linear(v / 255)))
  }
  const list = []
  if (cloth.length > 400 && !scene.allOver) {
    cloth.sort((a, b) => a[1] - b[1])
    const lit = cloth.slice(Math.floor(cloth.length * 0.45), Math.floor(cloth.length * 0.85))
    const mean = [0, 1, 2].map(k => lit.reduce((s, c) => s + c[k], 0) / lit.length)
    const d = distance(mean, want)
    // Cista bila by bez rezervy prisla o zahyby, proto ma volnejsi mez a rika to.
    const white = brightness(want) > WHITEST
    const limit = white ? 8 : 6
    const why = d >= limit ? `, víc než je povolených ${limit}` : white ? '. Bílá je schválně o kousek tmavší, aby byly vidět záhyby' : ''
    list.push(item('Barva', d < limit, `Osvětlená látka se od ${request.garment.color} liší o ${String(round(d)).replace('.', ',')} ΔE${why}.`))
  }
  if (all) list.push(item('Přepaly', burnt / all < 0.005, burnt / all < 0.005 ? 'Látka má kresbu i v nejsvětlejších místech.' : 'Část látky je přesvětlená do čisté bílé.'))
  const close = pixelCm < 0.035
  list.push(item('Struktura látky', scene.framing !== 'macro' || close, close ? 'Jsou vidět jednotlivá očka úpletu.' : 'Na celém tričku je vidět jen jemná kresba, očka ukáže makro.'))
  return list
}

/** Kontrast potisku proti latce. `colors` jsou prumerne barvy potisku. */
export const checkContrast = (request, images) => images.flatMap(({ rgba }) => {
  const shirt = hexToLinear(request.garment.color)
  let [clear, total] = [0, 0]
  for (let i = 0; i < rgba.length; i += 4 * 37) {
    if (rgba[i + 3] < 128) continue
    total++
    if (distance([rgba[i], rgba[i + 1], rgba[i + 2]].map(v => linear(v / 255)), shirt) > 18) clear++
  }
  if (!total) return [item('Čitelnost', false, 'Potisk je průhledný, na tričku nebude nic vidět.')]
  const ok = clear / total > 0.7
  return [item('Čitelnost', ok, ok ? 'Potisk je proti látce dobře vidět.' : 'Část potisku splývá s barvou trička.')]
})
