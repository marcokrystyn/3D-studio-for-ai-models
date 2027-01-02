// Náhrada backendu pro obyčejný prohlížeč: stejné názvy příkazů a tvary dat jako
// v apparel-studio/apps/desktop/src-tauri/src. Model je jen ukázkový tvar spočítaný tady,
// aby náhled, úpravy a krok zpět měly co ukazovat. V aplikaci se tenhle soubor nenačte.
//
// Adresa ?demo=setup ukáže první spuštění, ?demo=nomodel chybějící model,
// ?demo=error chybu výpočtu a ?demo=slow dlouhý výpočet.

const demo = new URLSearchParams(location.search).get('demo')
const wait = ms => new Promise(done => setTimeout(done, ms))

const listeners = {}
export const listen = (name, handler) => (listeners[name] ??= []).push(handler)
const emit = (name, payload) => listeners[name]?.forEach(handler => handler(payload))

/* ---------- Ukázkové tvary: vzdálenost od plochy a z ní uzavřená síť ---------- */

const { min, max, abs, hypot, sqrt, round, PI, cos, sin } = Math
const clamp = (v, lo, hi) => min(hi, max(lo, v))
const blend = (a, b, k) => {
  const h = clamp(0.5 + (0.5 * (b - a)) / k, 0, 1)
  return b + (a - b) * h - k * h * (1 - h)
}

// Jednotky jsou výšky modelu, +Z nahoru, předek k −Y.
const CUTS = {
  regular: { w: 0.33, sleeve: 0.3, hem: 0, v: 0 },
  oversized: { w: 0.42, sleeve: 0.36, hem: 0, v: 0 },
  slim: { w: 0.28, sleeve: 0.27, hem: 0, v: 0 },
  cropped: { w: 0.35, sleeve: 0.3, hem: 0.25, v: 0 },
  vneck: { w: 0.33, sleeve: 0.3, hem: 0, v: 0.16 },
}

const tee = cut => {
  const { w, sleeve, hem, v } = CUTS[cut]
  return (x, y, z) => {
    const side = abs(x)
    const folds = 0.006 * sin(x * 34 + 2 * sin(z * 7)) * clamp((0.75 - z) * 2, 0, 1)
    // Trup je zploštělý válec, ramena se k límci zvedají.
    const shoulder = 0.97 - side * 0.34
    const width = w + 0.02 * (1 - z)
    const torso = max((hypot(x / width, y / 0.15) - 1) * 0.13, z - shoulder)
    // Rukáv jde od ramene šikmo dolů. Dutina je uvnitř bez konce, tím je rukáv i lem otevřený.
    const dx = side - w * 0.72
    const dz = z - 0.8
    const along = dx * 0.78 - dz * 0.62
    const off = dx * 0.62 + dz * 0.78
    const arm = max((hypot(off / 0.125, y / 0.105) - 1) * 0.11, -along - 0.1)
    const outer = blend(torso, max(arm, along - sleeve), 0.05) + folds
    const inner = blend(torso, arm, 0.05) + folds + 0.026
    const neck = hypot(x / 0.125, (z - 1.0) / (0.1 + (y < 0 ? 0.045 + v * (1 - min(1, side / 0.11)) : 0))) - 1
    return max(outer, -inner, -neck * 0.09, hem - z)
  }
}

const mug = (x, y, z) => {
  const r = hypot(x, y)
  const wall = max(abs(r - 0.36) - 0.035, abs(z - 0.5) - 0.48)
  const floor = max(r - 0.38, abs(z - 0.06) - 0.04)
  const ring = hypot(hypot((x - 0.4) * 1.05, (z - 0.5) * 0.82) - 0.22, y) - 0.05
  return blend(min(wall, floor), max(ring, 0.37 - r), 0.03)
}

/** Surface nets: jeden vrchol na buňku, kterou plocha prochází. */
const meshOf = (field, [x0, y0, z0], [x1, y1, z1], cells) => {
  const step = max(x1 - x0, y1 - y0, z1 - z0) / cells
  const nx = Math.ceil((x1 - x0) / step) + 1
  const ny = Math.ceil((y1 - y0) / step) + 1
  const nz = Math.ceil((z1 - z0) / step) + 1
  const at = (i, j, k) => i + nx * (j + ny * k)
  const d = new Float32Array(nx * ny * nz)
  for (let k = 0; k < nz; k++)
    for (let j = 0; j < ny; j++)
      for (let i = 0; i < nx; i++) d[at(i, j, k)] = field(x0 + i * step, y0 + j * step, z0 + k * step)

  const ids = new Int32Array(d.length).fill(-1)
  const v = []
  const corners = [0, 1, 2, 3, 4, 5, 6, 7].map(c => [c & 1, (c >> 1) & 1, c >> 2])
  const edges = []
  for (let a = 0; a < 8; a++) for (const bit of [1, 2, 4]) if (!(a & bit)) edges.push([a, a | bit])
  for (let k = 0; k < nz - 1; k++)
    for (let j = 0; j < ny - 1; j++)
      for (let i = 0; i < nx - 1; i++) {
        const s = corners.map(c => d[at(i + c[0], j + c[1], k + c[2])])
        if (s.every(q => q < 0) || s.every(q => q >= 0)) continue
        const p = [0, 0, 0]
        let n = 0
        for (const [a, b] of edges) {
          if (s[a] < 0 === s[b] < 0) continue
          const t = s[a] / (s[a] - s[b])
          for (let q = 0; q < 3; q++) p[q] += corners[a][q] + t * (corners[b][q] - corners[a][q])
          n++
        }
        ids[at(i, j, k)] = v.length / 3
        v.push(x0 + (i + p[0] / n) * step, y0 + (j + p[1] / n) * step, z0 + (k + p[2] / n) * step)
      }

  const f = []
  const quad = (a, b, c, e, flip) => (flip ? f.push(a, c, b, a, e, c) : f.push(a, b, c, a, c, e))
  for (let k = 1; k < nz - 1; k++)
    for (let j = 1; j < ny - 1; j++)
      for (let i = 1; i < nx - 1; i++) {
        const here = d[at(i, j, k)] < 0
        const cell = (a, b, c) => ids[at(i - a, j - b, k - c)]
        if (here !== d[at(i + 1, j, k)] < 0) quad(cell(0, 1, 1), cell(0, 0, 1), cell(0, 0, 0), cell(0, 1, 0), !here)
        if (here !== d[at(i, j + 1, k)] < 0) quad(cell(1, 0, 1), cell(1, 0, 0), cell(0, 0, 0), cell(0, 0, 1), !here)
        if (here !== d[at(i, j, k + 1)] < 0) quad(cell(1, 1, 0), cell(0, 1, 0), cell(0, 0, 0), cell(1, 0, 0), !here)
      }
  // Dvě vyhlazení uberou schody na tenkých hranách.
  for (let pass = 0; pass < 2; pass++) {
    const sum = new Float32Array(v.length)
    const n = new Uint8Array(v.length / 3)
    for (let t = 0; t < f.length; t++) {
      const [a, b] = [f[t], f[t - (t % 3) + ((t + 1) % 3)]]
      for (let q = 0; q < 3; q++) sum[a * 3 + q] += v[b * 3 + q]
      n[a]++
    }
    for (let i = 0; i < v.length; i++) if (n[(i / 3) | 0]) v[i] += 0.6 * (sum[i] / n[(i / 3) | 0] - v[i])
  }
  return { v: Float32Array.from(v), f: Uint32Array.from(f) }
}

/* ---------- Síť v milimetrech: postavení, normály a GLB ---------- */

const bounds = v => {
  const lo = [Infinity, Infinity, Infinity]
  const hi = [-Infinity, -Infinity, -Infinity]
  for (let i = 0; i < v.length; i++) {
    lo[i % 3] = min(lo[i % 3], v[i])
    hi[i % 3] = max(hi[i % 3], v[i])
  }
  return { lo, hi, size: hi.map((h, i) => h - lo[i]) }
}

const map = (mesh, change) => {
  const v = new Float32Array(mesh.v.length)
  for (let i = 0; i < v.length; i += 3) v.set(change(mesh.v[i], mesh.v[i + 1], mesh.v[i + 2]), i)
  return { ...mesh, v }
}

/** Střed na nulu, nejnižší bod na podložku, podle potřeby nová výška. */
const place = (mesh, height) => {
  const { lo, hi, size } = bounds(mesh.v)
  const k = height ? height / size[2] : 1
  return map(mesh, (x, y, z) => [(x - (lo[0] + hi[0]) / 2) * k, (y - (lo[1] + hi[1]) / 2) * k, (z - lo[2]) * k])
}

const normals = ({ v, f }) => {
  const n = new Float32Array(v.length)
  for (let t = 0; t < f.length; t += 3) {
    const [a, b, c] = [f[t] * 3, f[t + 1] * 3, f[t + 2] * 3]
    const [ux, uy, uz] = [v[b] - v[a], v[b + 1] - v[a + 1], v[b + 2] - v[a + 2]]
    const [wx, wy, wz] = [v[c] - v[a], v[c + 1] - v[a + 1], v[c + 2] - v[a + 2]]
    const cross = [uy * wz - uz * wy, uz * wx - ux * wz, ux * wy - uy * wx]
    for (const p of [a, b, c]) for (let q = 0; q < 3; q++) n[p + q] += cross[q]
  }
  for (let i = 0; i < n.length; i += 3) {
    const l = hypot(n[i], n[i + 1], n[i + 2]) || 1
    for (let q = 0; q < 3; q++) n[i + q] /= l
  }
  return n
}

/** Stejné uspořádání jako crates/engine/src/export/glb.rs: metry, +Y nahoru, barvy lineárně v 16 bitech. */
const glb = mesh => {
  const count = mesh.v.length / 3
  const turn = (a, k) => {
    const out = new Float32Array(a.length)
    for (let i = 0; i < a.length; i += 3) out.set([a[i] * k, a[i + 2] * k, -a[i + 1] * k], i)
    return out
  }
  const colors = new Uint16Array(count * 4)
  const linear = mesh.color.map(c => round(65535 * (c <= 10 ? c / 255 / 12.92 : ((c / 255 + 0.055) / 1.055) ** 2.4)))
  for (let i = 0; i < count; i++) colors.set([...linear, 65535], i * 4)
  const parts = [turn(mesh.v, 0.001), turn(normals(mesh), 1), colors, mesh.f]
  let offset = 0
  const views = parts.map(part => {
    const view = { buffer: 0, byteOffset: offset, byteLength: part.byteLength }
    offset += part.byteLength
    return view
  })
  const accessor = (view, componentType, n, type, extra) => ({ bufferView: view, componentType, count: n, type, ...extra })
  let json = JSON.stringify({
    asset: { version: '2.0' },
    scene: 0,
    scenes: [{ nodes: [0] }],
    nodes: [{ mesh: 0 }],
    meshes: [{ primitives: [{ attributes: { POSITION: 0, NORMAL: 1, COLOR_0: 2 }, indices: 3, material: 0 }] }],
    materials: [{ pbrMetallicRoughness: { metallicFactor: 0, roughnessFactor: 0.85 } }],
    accessors: [
      accessor(0, 5126, count, 'VEC3'),
      accessor(1, 5126, count, 'VEC3'),
      accessor(2, 5123, count, 'VEC4', { normalized: true }),
      accessor(3, 5125, mesh.f.length, 'SCALAR'),
    ],
    bufferViews: views,
    buffers: [{ byteLength: offset }],
  })
  json += ' '.repeat((4 - (json.length % 4)) % 4)
  const out = new Uint8Array(28 + json.length + offset)
  const head = new DataView(out.buffer)
  ;[0x46546c67, 2, out.length, json.length, 0x4e4f534a].forEach((n, i) => head.setUint32(i * 4, n, true))
  out.set(new TextEncoder().encode(json), 20)
  head.setUint32(20 + json.length, offset, true)
  head.setUint32(24 + json.length, 0x004e4942, true)
  parts.forEach((part, i) => out.set(new Uint8Array(part.buffer), 28 + json.length + views[i].byteOffset))
  return out.buffer
}

/* ---------- Knihovna a souhrny ---------- */

const store = new Map()
let serial = 0

const report = ({ mesh }) => {
  const { size } = bounds(mesh.v)
  const issues = []
  if (max(size[0], size[1]) > 220 || size[2] > 250)
    issues.push({
      level: 'error',
      text: 'The model does not fit the printer (220 x 220 x 250 mm).',
      fix: `scale ${(Math.floor(min(220 / max(size[0], size[1]), 250 / size[2]) * 1000) / 1000).toFixed(3)}`,
    })
  if (size[2] < 60) issues.push({ level: 'warning', text: '8.2 % of the walls are thinner than 1.2 mm.', fix: 'scale 1.50' })
  issues.push({ level: 'warning', text: '14 % of the surface needs support (over 45° from the vertical).' })
  return {
    size_mm: size.map(s => round(s * 10) / 10),
    triangles: mesh.f.length / 3,
    printable: !issues.some(i => i.level === 'error'),
    issues,
  }
}

const keep = (mesh, entry) => {
  const id = (++serial).toString(16).padStart(12, '5a3e1e000000')
  const { size_mm, triangles } = report({ mesh })
  store.set(id, { mesh, entry: { id, parent: null, instruction: null, created: Math.floor(Date.now() / 1000), size_mm, triangles, ...entry } })
  return id
}

const summary = (id, notes = []) => ({ mesh_id: id, ...report(store.get(id)), notes })
const find = id => {
  if (!store.has(id)) throw `there is no model \`${id}\``
  return store.get(id)
}

const rgb = hex => [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16))

const makeTee = ({ cut = 'regular', color = '#d8d8d8', height_mm = 120 }) => {
  const reach = CUTS[cut].w + CUTS[cut].sleeve
  const mesh = meshOf(tee(cut), [-reach - 0.1, -0.24, -0.04], [reach + 0.1, 0.24, 1.04], 120)
  return place({ ...mesh, color: rgb(color) }, height_mm)
}

const makeMug = (height_mm = 80) =>
  place({ ...meshOf(mug, [-0.48, -0.46, -0.06], [0.74, 0.46, 1.06], 90), color: [196, 128, 88] }, height_mm)

/** Jen to, co jde ukázat na ukázkovém tvaru. Ostatní příkazy projdou beze změny tvaru. */
const apply = (mesh, step) => {
  const [name, ...a] = step.trim().toLowerCase().split(/\s+/)
  const n = Number(a[0])
  if (name === 'height') return place(mesh, n)
  if (name === 'scale') return place(map(mesh, (x, y, z) => [x * n, y * n, z * n]))
  if (name === 'stretch') return place(map(mesh, (x, y, z) => [x * a[0], y * a[1], z * a[2]]))
  if (name === 'color') return { ...mesh, color: rgb(a[0]) }
  if (name === 'mirror') {
    const flipped = map(mesh, (x, y, z) => [a[0] === 'x' ? -x : x, a[0] === 'y' ? -y : y, a[0] === 'z' ? -z : z])
    return place({ ...flipped, f: flipped.f.map((_, i, f) => f[i - (i % 3) + [0, 2, 1][i % 3]]) })
  }
  if (name === 'rotate') {
    const t = (Number(a[1]) * PI) / 180
    const [c, s] = [cos(t), sin(t)]
    const turn = { x: (x, y, z) => [x, c * y - s * z, s * y + c * z], y: (x, y, z) => [c * x + s * z, y, c * z - s * x], z: (x, y, z) => [c * x - s * y, s * x + c * y, z] }
    return place(map(mesh, turn[a[0]]))
  }
  if (name === 'simplify' && !(n >= 100)) throw `\`${step}\`: must be between 100 and 5000000`
  return { ...mesh }
}

/* ---------- Příkazy ---------- */

const MODELS = [
  { id: 'triposr', name: 'TripoSR', tier: 'balanced', license: 'MIT', size_mb: 1854, downloaded: false },
  { id: 'triposr-int8', name: 'TripoSR, smaller', tier: 'fast', license: 'MIT', size_mb: 612, downloaded: false },
  {
    id: 'hunyuan3d-mini',
    name: 'Hunyuan3D-2 mini',
    tier: 'balanced',
    license: 'Tencent Hunyuan 3D 2.0 Community License',
    size_mb: 4424,
    downloaded: false,
    blocked: 'the licence does not apply in the European Union, the United Kingdom and South Korea, and forbids using the model or its results there',
  },
  {
    id: 'trellis',
    name: 'TRELLIS',
    tier: 'quality',
    license: 'MIT',
    size_mb: 2840,
    downloaded: false,
    blocked: 'needs an NVIDIA GPU with 16 GB and sparse CUDA operators that ONNX Runtime does not have, a Python sidecar is planned',
  },
]
if (!['setup', 'nomodel'].includes(demo)) MODELS[0].downloaded = true

const CLIENTS = [
  { client: 'claude-code', config: '~/.claude.json', installed: true, registered: false },
  { client: 'claude-desktop', config: '~/Claude/claude_desktop_config.json', installed: false, registered: false },
  { client: 'chatgpt', config: null, installed: false, registered: false },
]

const preset = (description, height_mm, source = 'image') => ({ description, height_mm, source })
const PACKS = [
  {
    id: 'apparel-core',
    version: '1.0.0',
    description: 'From a picture or a drawing in code to a model ready for the printer',
    tier: 'free',
    presets: {
      default: preset('Any single object from a picture, 80 mm tall', 80),
      draft: preset('Small and light model for a quick look', 50),
      scad: preset('Exact parametric part from OpenSCAD code in options.script, needs OpenSCAD installed', null, 'scad'),
    },
  },
  { id: 'apparel-hoodie', version: '0.1.0', description: 'Hoodies from a picture', tier: 'free', presets: { hoodie: preset('Hoodie from a picture, 120 mm tall', 120) } },
  {
    id: 'apparel-tee',
    version: '1.0.0',
    description: 'T-shirts: from a picture or from a real pattern',
    tier: 'free',
    presets: { tee: preset('T-shirt from a picture, 120 mm tall', 120), 'tee-pattern': preset('T-shirt from a sewn pattern on an invisible body, no picture needed', 120, 'garment') },
  },
]

let wizardDone = demo !== 'setup'
const pace = demo === 'slow' ? 12000 : 900

const commands = {
  async save_picture(bytes) {
    if (!(bytes instanceof Uint8Array)) throw 'the picture must be sent as raw bytes'
    if (!bytes.length || bytes.length > 40_000_000) throw 'the picture is empty or larger than 40 MB'
    return '/sample/cache/picture.picture'
  },
  async generate_3d({ imagePath, preset: name, options = {} }) {
    const picture = name !== 'tee-pattern'
    if (picture && !imagePath) throw `preset \`${name}\` needs image_path`
    for (const stage of picture ? ['background', 'shape', 'surface', 'colour', 'repair'] : ['pattern', 'repair']) {
      emit('generate-progress', stage)
      await wait(pace)
      if (demo === 'error') throw 'The object in the picture could not be told from the background. Try a picture with a plain background.'
    }
    const mesh = picture ? makeMug(options.height_mm) : makeTee(options)
    const id = keep(mesh, { preset: name, source: picture ? imagePath : JSON.stringify(options) })
    return summary(id, picture ? ['The sides the picture does not show are a guess.'] : [])
  },
  async refine_3d({ meshId, instruction }) {
    const { mesh, entry } = find(meshId)
    await wait(350)
    const next = instruction.split(';').reduce(apply, mesh)
    return summary(keep(next, { preset: entry.preset, source: entry.source, parent: meshId, instruction }))
  },
  validate_mesh: async ({ meshId }) => report(find(meshId)),
  async export_mesh({ meshId, format }) {
    await wait(300)
    return `C:\\Users\\you\\.apparel-studio\\exports\\${find(meshId).entry.preset}-${meshId}.${format}`
  },
  preview_mesh: async ({ meshId }) => glb(find(meshId).mesh),
  list_library: async () => [...store.values()].map(s => s.entry).reverse(),
  wizard_state: async () => ({
    done: wizardDone,
    hardware: {
      gpu: { name: 'NVIDIA GeForce RTX 5060', vram_mb: 8151, nvidia: true },
      ram_mb: 32480,
      selected_model: 'triposr',
      backend: 'cpu',
      reason: 'runs on the processor with 32480 MB of memory',
    },
    model: { ...MODELS[0] },
    clients: CLIENTS.map(c => ({ ...c })),
  }),
  finish_wizard: async () => void (wizardDone = true),
  get_models_status: async () => MODELS.map(m => ({ ...m })),
  async download_model({ id }) {
    const model = MODELS.find(m => m.id === id)
    if (model.blocked) throw `${model.name}: ${model.blocked}`
    const files = [['triposr_encoder.onnx', 1678e6], ['triposr_decoder.onnx', 180692], ['u2net.onnx', 176e6], ['onnxruntime-win-x64-1.32.0.zip', 97e6]]
    for (const [file, total] of files)
      for (let i = 1; i <= 12; i++) {
        emit('download-progress', { model: id, file, done: round((total * i) / 12), total })
        await wait(demo === 'slow' ? 1500 : 120)
      }
    model.downloaded = true
  },
  delete_model: async ({ id }) => void (MODELS.find(m => m.id === id).downloaded = false),
  list_skills: async () => ({ packs: PACKS, errors: [] }),
  get_token_stats: async () => ({ requests: 48, tokens: 11240, tokens_saved: 27310, baseline: 38550 }),
  async register_mcp({ client }) {
    await wait(400)
    if (client === 'chatgpt')
      throw 'ChatGPT has no settings file this application could edit. If your version supports local MCP servers, add one by hand: command "C:\\Program Files\\Apparel Studio\\apparel-studio.exe", argument mcp'
    if (client === 'claude-desktop') throw 'Claude Desktop is not installed for this user'
    CLIENTS[0].registered = true
    return 'Claude Code is connected. It applies to new conversations.'
  },
  set_update_channel: async () => {},
  async check_update() {
    await wait(500)
    return { version: '0.2.0', notes: 'Sample release notes.' }
  },
  async install_update() {
    for (let i = 1; i <= 20; i++) {
      emit('update-progress', [i * 1e6, 20e6])
      await wait(100)
    }
    throw 'This is a browser preview, nothing was installed.'
  },
}

export const invoke = async (name, args) => {
  // Volající nesmí dostat odpověď dřív, než by ji dostal z aplikace.
  await wait(20)
  return commands[name](args)
}

// Knihovna s několika modely, aby bylo co ukázat.
if (demo !== 'setup') {
  const day = 86400
  const now = Math.floor(Date.now() / 1000)
  const mugId = keep(makeMug(80), { preset: 'default', source: 'C:\\Pictures\\mug.png', created: now - 3 * day })
  keep(place(store.get(mugId).mesh, 110), { preset: 'default', source: 'C:\\Pictures\\mug.png', parent: mugId, instruction: 'height 110', created: now - 3 * day + 400 })
  keep(makeTee({ cut: 'oversized', color: '#1f3d2f' }), { preset: 'tee-pattern', source: '{"cut":"oversized","color":"#1f3d2f"}', created: now - day })
}
