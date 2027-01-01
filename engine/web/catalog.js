// Design system studia: vsechno, z ceho se mockup sklada. Ctou ho engine, most i stranka.

/** Kazda volba: nazev pro lidi a kdy se hodi. Poradi odpovida cislum v enginu. */
export const TYPES = {
  ghost: 'Na neviditelné figuríně',
  'flat-lay': 'Položené, pohled shora',
}
export const CUTS = {
  regular: 'Klasický',
  oversized: 'Oversized, spadlá ramena',
  slim: 'Úzký',
  cropped: 'Zkrácený',
  vneck: 'Klasický s véčkem',
}
export const FABRICS = {
  jersey: 'Bavlněný úplet 180 g',
  heavy: 'Těžká bavlna 240 g',
  heather: 'Melír',
  washed: 'Předpraná, vybledlá',
}
export const TECHNIQUES = {
  screen: 'Sítotisk',
  dtg: 'Digitální tisk',
  puff: 'Pěnový 3D potisk',
  vinyl: 'Fólie',
  embroidery: 'Výšivka',
}
export const SURFACES = {
  smooth: 'Hladké',
  concrete: 'Beton',
  linen: 'Plátno',
  wood: 'Dřevo',
}
export const FRAMINGS = {
  full: 'Celé tričko',
  detail: 'Detail potisku',
  macro: 'Makro látky',
}
export const RATIOS = { '4:5': 4 / 5, '1:1': 1, '3:4': 3 / 4, '16:9': 16 / 9, '9:16': 9 / 16 }
export const LIGHT_NAMES = {
  studio: 'Studio',
  soft: 'Jemné',
  dramatic: 'Dramatické',
  raking: 'Boční, ukáže látku',
  overhead: 'Shora',
  rim: 'Obrysové',
  sun: 'Ostré slunce',
}
/** Barva podkladu, kdyz ji nikdo neurci. */
export const SURFACE_COLORS = { smooth: '#e6e6e6', concrete: '#b9b6b0', linen: '#d8cdb8', wood: '#8a6244' }

/** Uhly pro sadu zaberu kolem dokola. */
export const TURNAROUND = { ghost: ['front', 'three-quarter', 'left', 'back'], 'flat-lay': ['front', 'back'] }

/**
 * Rozmery strihu ve velikosti L v cm. Stejna cisla ma engine v pattern.rs,
 * shodu hlida test. neck = spodni hrana limce pod ramenem.
 */
export const SIZES = {
  regular: { neckFront: 12.3, neckBack: 4.3, length: 71, chest: 53, sleeve: 22, frontCenter: 37, backCenter: 35, cuff: 18.5, shoulders: 48 },
  oversized: { neckFront: 12, neckBack: 4.8, length: 74, chest: 61, sleeve: 24, frontCenter: 38, backCenter: 37, cuff: 21, shoulders: 56 },
  slim: { neckFront: 12.2, neckBack: 4, length: 70, chest: 49, sleeve: 19, frontCenter: 36, backCenter: 34, cuff: 16, shoulders: 44 },
  cropped: { neckFront: 11.7, neckBack: 4.3, length: 56, chest: 56.6, sleeve: 20.5, frontCenter: 30, backCenter: 28, cuff: 19.5, shoulders: 52 },
  vneck: { neckFront: 17.7, neckBack: 3.9, length: 71, chest: 53, sleeve: 22, frontCenter: 40, backCenter: 35, cuff: 18.5, shoulders: 48 },
}
export const SLEEVE_CENTER = 11.5

/** Soubor s ustalenym trickem pro zvolenou scenu. */
export const garmentFile = ({ type, cut, fabric }, angle) =>
  `${cut}-${type === 'flat-lay' ? `flat-${angle === 'back' ? 'back' : 'front'}` : `ghost-${fabric === 'heavy' ? 'heavy' : 'light'}`}.bin`
