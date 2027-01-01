// Jeden worker = jedna instance enginu. Dostane scenu a pak pocita pasy obrazu.
let wasm

const bytes = (ptr, n) => new Uint8Array(wasm.memory.buffer, ptr, n)

const withBuffer = (data, fn) => {
  const ptr = wasm.alloc(data.byteLength)
  bytes(ptr, data.byteLength).set(new Uint8Array(data.buffer, data.byteOffset, data.byteLength))
  try {
    return fn(ptr)
  } finally {
    wasm.release(ptr, data.byteLength)
  }
}

const actions = {
  async init({ module }) {
    wasm = (await WebAssembly.instantiate(module, {})).exports
  },
  paint({ garment, background, prints }) {
    wasm.set_colors(garment, background)
    for (const p of prints)
      withBuffer(p.rgba, ptr => wasm.add_print(ptr, p.width, p.height, p.place, p.cm, p.dx, p.dy))
  },
  scene({ view, width, height, zoom, light }) {
    wasm.set_scene(view, width, height, zoom, light.key, light.fill, light.top, light.sky)
  },
  rows({ y0, y1, width, spp, seed, channels }) {
    const ptr = wasm.render_rows(y0, y1, spp, seed)
    return new Float32Array(wasm.memory.buffer, ptr, (y1 - y0) * width * channels).slice()
  },
  develop({ pixels, width, height, spp, exposure }) {
    return withBuffer(pixels, ptr => bytes(wasm.develop_rows(ptr, width, height, spp, exposure), width * height * 4).slice())
  },
  model({ size }) {
    const texture = bytes(wasm.model_texture(size), size * size * 4).slice()
    const count = wasm.model_mesh()
    return {
      texture,
      data: new Float32Array(wasm.memory.buffer, wasm.model_data(), count * 8).slice(),
      index: new Uint32Array(wasm.memory.buffer, wasm.model_index(), wasm.model_index_len()).slice(),
    }
  },
}

onmessage = async ({ data: { id, action, args } }) => {
  try {
    const value = await actions[action](args)
    const list = value?.texture ? [value.texture, value.data, value.index] : value ? [value] : []
    postMessage({ id, value }, list.map(v => v.buffer))
  } catch (error) {
    postMessage({ id, error: String(error?.message ?? error) })
  }
}
