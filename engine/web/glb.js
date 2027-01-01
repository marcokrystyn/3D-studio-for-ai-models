/** Slozi 3D model ve formatu GLB z dat enginu. */
export const buildGlb = async ({ data, index, texture }, size) => {
  const canvas = new OffscreenCanvas(size, size)
  canvas.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(texture.buffer), size, size), 0, 0)
  const png = new Uint8Array(await (await canvas.convertToBlob({ type: 'image/png' })).arrayBuffer())
  const count = data.length / 8
  const min = [Infinity, Infinity, Infinity]
  const max = [-Infinity, -Infinity, -Infinity]
  for (let i = 0; i < count; i++)
    for (let k = 0; k < 3; k++) {
      min[k] = Math.min(min[k], data[i * 8 + k])
      max[k] = Math.max(max[k], data[i * 8 + k])
    }
  const pad = n => (4 - (n % 4)) % 4
  const json = {
    asset: { version: '2.0', generator: '3D studio' },
    scene: 0,
    scenes: [{ nodes: [0] }],
    nodes: [{ mesh: 0, name: 'tshirt' }],
    meshes: [{ primitives: [{ attributes: { POSITION: 0, NORMAL: 1, TEXCOORD_0: 2 }, indices: 3, material: 0 }] }],
    materials: [{ doubleSided: true, pbrMetallicRoughness: { baseColorTexture: { index: 0 }, metallicFactor: 0, roughnessFactor: 0.92 } }],
    textures: [{ source: 0 }],
    images: [{ bufferView: 2, mimeType: 'image/png' }],
    accessors: [
      { bufferView: 0, byteOffset: 0, componentType: 5126, count, type: 'VEC3', min, max },
      { bufferView: 0, byteOffset: 12, componentType: 5126, count, type: 'VEC3' },
      { bufferView: 0, byteOffset: 24, componentType: 5126, count, type: 'VEC2' },
      { bufferView: 1, componentType: 5125, count: index.length, type: 'SCALAR' },
    ],
    bufferViews: [
      { buffer: 0, byteOffset: 0, byteLength: data.byteLength, byteStride: 32, target: 34962 },
      { buffer: 0, byteOffset: data.byteLength, byteLength: index.byteLength, target: 34963 },
      { buffer: 0, byteOffset: data.byteLength + index.byteLength, byteLength: png.length },
    ],
    buffers: [{ byteLength: data.byteLength + index.byteLength + png.length + pad(png.length) }],
  }
  const text = new TextEncoder().encode(JSON.stringify(json))
  const head = (length, type) => new Uint32Array([length, type])
  const textPad = new Uint8Array(pad(text.length)).fill(32)
  const bin = json.buffers[0].byteLength
  const total = 12 + 8 + text.length + textPad.length + 8 + bin
  return new Blob(
    [new Uint32Array([0x46546c67, 2, total]), head(text.length + textPad.length, 0x4e4f534a), text, textPad,
      head(bin, 0x004e4942), data, index, png, new Uint8Array(pad(png.length))],
    { type: 'model/gltf-binary' },
  )
}
