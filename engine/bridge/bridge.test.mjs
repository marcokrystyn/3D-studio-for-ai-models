import assert from 'node:assert/strict'
import { request as http } from 'node:http'
import { after, before, test } from 'node:test'
import { checkRequest, readScene } from '../web/request.js'
import { createStudio } from './server.mjs'

const plan = {
  garmentColor: '#1a1a1a',
  prints: [{ image: 'p1', placement: 'front', widthCm: 28, offsetXCm: 0, offsetYCm: -8 }],
  angle: 'front',
  scene: { light: 'studio', background: '#e6e6e6', framing: 'full' },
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
  assert.match(prompt, /mockup-designer/)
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
