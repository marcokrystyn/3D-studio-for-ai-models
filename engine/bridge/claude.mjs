// Spusti Claude Code pod uctem, ke kteremu je clovek na tomto pocitaci prihlaseny.
import { spawn } from 'node:child_process'
import { fileURLToPath } from 'node:url'

const STUDIO = fileURLToPath(new URL('../../', import.meta.url))
const LIMIT = 180_000

const ARGS = [
  '-p',
  '--output-format', 'json',
  // Jen skilly ze studia: zadne soubory, prikazy, internet ani osobni nastaveni.
  '--tools', 'Skill',
  '--allowedTools', 'Skill',
  '--permission-mode', 'dontAsk',
  '--setting-sources', 'project',
  '--strict-mcp-config',
  '--no-session-persistence',
]

export const askClaude = (prompt, schema, { signal } = {}) =>
  new Promise((resolve, reject) => {
    const args = [...ARGS, '--json-schema', JSON.stringify(schema)]
    if (process.env.STUDIO_MODEL) args.push('--model', process.env.STUDIO_MODEL)
    const child = spawn(process.env.STUDIO_CLAUDE ?? 'claude', args, { cwd: STUDIO, windowsHide: true, timeout: LIMIT, signal })
    let out = ''
    let err = ''
    child.stdout.setEncoding('utf8').on('data', d => { out += d })
    child.stderr.setEncoding('utf8').on('data', d => { err += d })
    child.stdin.on('error', () => {})
    child.stdin.end(prompt)
    child.on('error', e => reject(new Error(e.code === 'ENOENT'
      ? 'Claude Code není nainstalovaný. Nainstaluj ho a přihlas se příkazem claude.'
      : e.message)))
    child.on('close', () => {
      let reply
      try {
        reply = JSON.parse(out)
      } catch {
        console.error(err || out)
        return reject(new Error('Claude neodpověděl včas nebo srozumitelně'))
      }
      if (reply.is_error || !reply.structured_output) {
        console.error(reply.result ?? reply)
        return reject(new Error('Claude návrh nedokončil. Zkontroluj, že jsi přihlášený: spusť v terminálu claude.'))
      }
      resolve(reply.structured_output)
    })
  })
