import assert from 'node:assert/strict'
import { request as http } from 'node:http'
import { after, before, test } from 'node:test'
import { readFile } from 'node:fs/promises'
import { CUTS, garmentFile, SIZES, SLEEVE_CENTER, TYPES, FABRICS } from '../web/catalog.js'
import { checkPrints, fitPrint } from '../web/quality.js'
import { checkRequest, imageSize, readScene } from '../web/request.js'
import { createStudio } from './server.mjs'

const plan = {
  questions: [],
  brief: ['Tričko: klasické'],
  garmentColor: '#1a1a1a',
  prints: [{ image: 'p1', placement: 'front', technique: 'puff', widthCm: 28, offsetXCm: 0, offsetYCm: -4 }],
  angles: ['front', 'left', 'back'],
  scene: { type: 'ghost', cut: 'regular', fabric: 'jersey', light: 'studio', surface: 'smooth', background: '#e6e6e6', framing: 'full', ratio: '4:5', allOver: false },
  renderTshirt: true,
  promptPack: [],
  note: 'Černé tričko.',
}
let answer
let prompt
const studio = createStudio({ ask: async p => { prompt = p; return answer } })
before(() => new Promise(r => studio.listen(0, '127.0.0.1', r)))
after(() => studio.close())

const call = (path, { method = 'GET', headers = {}, body } = {}) => new Promise((resolve, reject) => {
  const { port } = studio.address()
  const req = http({ port, host: '127.0.0.1', path, method, headers: { host: `localhost:${port}`, ...headers } }, res => {
    let text = ''
    res.on('data', d => { text += d }).on('end', () => resolve({ status: res.statusCode, text, headers: res.headers }))
  })
  req.on('error', reject).end(body)
})
const design = (body, headers) =>
  call('/api/design', { method: 'POST', headers: { 'content-type': 'application/json', ...headers }, body: JSON.stringify(body) })
const brief = { wish: 'černé tričko s logem', images: [{ id: 'p1', name: 'logo.png', widthPx: 800, heightPx: 600, secret: 'x' }] }

test('navrh se prevede na pozadavek podle kontraktu', async () => {
  answer = plan
  const res = await design(brief)
  const { request, scene } = JSON.parse(res.text)
  assert.equal(res.status, 200)
  assert.equal(checkRequest(request), null)
  assert.equal(request.prints[0].imageUrl, 'p1')
  assert.equal(readScene(scene).quality, 'standard')
  assert.deepEqual(scene.technique, ['puff'])
  assert.match(prompt, /mockup-designer/)
  assert.match(prompt, /Flat lay \(overhead catalog\)/)
  assert.doesNotMatch(prompt, /secret/)
})

test('vymysleny obrazek se odmitne', async () => {
  answer = { ...plan, prints: [{ ...plan.prints[0], image: 'jiny' }] }
  assert.equal((await design(brief)).status, 502)
})

test('cizi web ani cizi host se k uctu nedostane', async () => {
  answer = plan
  assert.equal((await design(brief, { origin: 'https://example.com' })).status, 403)
  assert.equal((await design(brief, { host: 'example.com:80' })).status, 403)
  assert.equal((await call('/api/design', { method: 'POST', headers: { 'content-type': 'text/plain' }, body: '{}' })).status, 405)
})

test('ven jdou jen slozky web a demo', async () => {
  const wasm = await call('/web/studio_engine.wasm')
  assert.equal(wasm.status, 200)
  assert.equal(wasm.headers['content-type'], 'application/wasm')
  for (const path of ['/bridge/server.mjs', '/web/..%2fbridge/server.mjs', '/..%2f..%2fCLAUDE.md', '/Cargo.toml'])
    assert.equal((await call(path)).status, 404, path)
})

test('pozadavek mimo kontrakt engine popise', () => {
  const good = { contractVersion: '0.1', requestId: 'a', garment: { type: 'tshirt', color: '#ffffff' }, camera: { angle: 'front' }, outputs: ['image'] }
  assert.equal(checkRequest(good), null)
  for (const bad of [
    null, {}, { ...good, extra: 1 }, { ...good, contractVersion: '0.2' }, { ...good, garment: { type: 'hoodie', color: '#ffffff' } },
    { ...good, garment: { type: 'tshirt', color: 'red' } }, { ...good, outputs: [] }, { ...good, outputs: ['image', 'image'] },
    { ...good, prints: [{ imageUrl: 'a', placement: 'front', widthCm: 0 }] },
  ]) assert.equal(typeof checkRequest(bad), 'string')
})

test('otazky zastavi vykresleni, ale jen jednou', async () => {
  answer = { ...plan, questions: ['Jakou barvu?', 'Kam potisk?', 'Jakou látku?', 'Navíc?'] }
  const first = JSON.parse((await design(brief)).text)
  assert.equal(first.questions.length, 3)
  assert.equal(first.request, undefined)
  const second = JSON.parse((await design({ ...brief, answers: [{ question: 'Jakou barvu?', answer: 'černou' }] })).text)
  assert.deepEqual(second.questions, [])
  assert.ok(second.request)
  assert.match(prompt, /černou/)
})

test('potisk pres okraj se zmensi a zakaznik se to dozvi', async () => {
  answer = { ...plan, prints: [{ ...plan.prints[0], widthCm: 60, offsetYCm: -30 }] }
  const { request, changes } = JSON.parse((await design(brief)).text)
  assert.equal(changes.length, 1)
  const images = [{ width: 800, height: 600 }]
  for (const cut of Object.keys(CUTS)) {
    const { print } = fitPrint(request.prints[0], 600 / 800, cut)
    const list = checkPrints({ ...request, prints: [print] }, readScene({ cut }), images)
    assert.ok(list.find(c => c.name === 'Umístění').ok, cut)
  }
})

test('polozene tricko jde jen zepredu a zezadu', async () => {
  answer = { ...plan, scene: { ...plan.scene, type: 'flat-lay' } }
  assert.deepEqual(JSON.parse((await design(brief)).text).angles, ['front', 'back'])
  assert.throws(() => readScene({ type: 'flat-lay' }, 'left'))
})

test('format obrazku drzi pomer i pocet bodu', () => {
  for (const [ratio, want] of [['1:1', 1], ['16:9', 16 / 9], ['9:16', 9 / 16], ['4:5', 0.8]]) {
    const { width, height } = imageSize(readScene({ ratio }))
    assert.ok(Math.abs(width / height - want) < 0.01 && Math.abs(width * height - 1.25e6) < 3000, ratio)
  }
})

test('rozmery v katalogu sedi s enginem a zadny tvar nechybi', async () => {
  const { instance } = await WebAssembly.instantiate(await readFile(new URL('../web/studio_engine.wasm', import.meta.url)), {})
  const order = ['neckFront', 'neckBack', 'length', 'chest', 'sleeve', 'frontCenter', 'backCenter', 'cuff', 'shoulders']
  Object.keys(CUTS).forEach((cut, i) => {
    order.forEach((key, k) => assert.ok(Math.abs(instance.exports.cut_size(i, k) - SIZES[cut][key]) < 0.06, `${cut} ${key}`))
  })
  assert.equal(instance.exports.cut_size(0, 9), SLEEVE_CENTER)
  for (const type of Object.keys(TYPES)) for (const cut of Object.keys(CUTS)) for (const fabric of Object.keys(FABRICS)) for (const angle of ['front', 'back'])
    assert.ok((await readFile(new URL(`../web/garments/${garmentFile({ type, cut, fabric }, angle)}`, import.meta.url))).length > 1e5)
})

test('stranka dostane seznam skillu', async () => {
  const list = JSON.parse((await call('/api/skills')).text)
  const main = list.find(s => s.name === 'apparel-mockup-studio')
  assert.match(main.description, /^Generates realistic 3D apparel mockups[\s\S]*on a garment\.$/)
  assert.ok(list.every(s => s.description.length > 20))
})
