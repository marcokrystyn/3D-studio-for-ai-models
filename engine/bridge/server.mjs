// Mistni studio: node engine/bridge/server.mjs
import { createServer } from 'node:http'
import { randomUUID } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import { extname, resolve, sep } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { askClaude } from './claude.mjs'
import { listSkills, readExtras } from './skills.mjs'
import { buildPrompt, readBrief, SCHEMA, toRequest } from './plan.mjs'

const ROOT = fileURLToPath(new URL('../', import.meta.url))
const PUBLIC = ['web', 'demo'].map(d => resolve(ROOT, d) + sep)
const TYPES = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8',
  '.wasm': 'application/wasm', '.svg': 'image/svg+xml', '.png': 'image/png',
}
const MAX_BODY = 64 * 1024

const readJson = async req => {
  let text = ''
  for await (const chunk of req.setEncoding('utf8')) {
    text += chunk
    if (text.length > MAX_BODY) throw new Error('Zadání je moc dlouhé')
  }
  return JSON.parse(text)
}

export const createStudio = ({ ask = askClaude } = {}) => {
  let busy = false
  return createServer(async (req, res) => {
    const json = (status, body) => res.writeHead(status, { 'content-type': 'application/json' }).end(JSON.stringify(body))
    // Cizi web nesmi pres prohlizec utracet z uctu uzivatele.
    const host = req.headers.host ?? ''
    const local = /^(localhost|127\.0\.0\.1):\d+$/.test(host)
    const origin = req.headers.origin
    if (!local || (origin && origin !== `http://${host}`)) return json(403, { error: 'Jen pro místní studio' })
    const path = new URL(req.url, 'http://x').pathname

    if (path === '/api/design') {
      if (req.method !== 'POST' || !req.headers['content-type']?.startsWith('application/json'))
        return json(405, { error: 'Pošli POST s JSON' })
      if (busy) return json(429, { error: 'Claude ještě pracuje na předchozím návrhu' })
      busy = true
      const stop = new AbortController()
      res.on('close', () => stop.abort())
      try {
        const brief = readBrief(await readJson(req))
        const plan = await ask(buildPrompt(brief, await readExtras()), SCHEMA, { signal: stop.signal })
        json(200, toRequest(plan, brief, randomUUID()))
      } catch (e) {
        if (!res.destroyed) json(e instanceof SyntaxError ? 400 : 502, { error: e.message })
      } finally {
        busy = false
      }
      return
    }

    if (path === '/api/skills') {
      try {
        return json(200, await listSkills())
      } catch {
        return json(500, { error: 'Skilly se nepodařilo načíst' })
      }
    }

    if (path === '/') return res.writeHead(302, { location: '/demo/index.html' }).end()
    let file
    try {
      file = resolve(ROOT, `.${decodeURIComponent(path)}`)
    } catch {
      return res.writeHead(400).end()
    }
    if (!PUBLIC.some(d => file.startsWith(d))) return res.writeHead(404).end()
    try {
      const body = await readFile(file)
      res.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream', 'cache-control': 'no-cache' }).end(body)
    } catch {
      res.writeHead(404).end()
    }
  })
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const port = Number(process.env.PORT) || 4173
  createStudio().listen(port, '127.0.0.1', () => console.log(`Studio běží na http://localhost:${port}`))
}
