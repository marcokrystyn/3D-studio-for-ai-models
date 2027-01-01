// Skilly studia pro stranku a prilohy, ktere Claude dostane rovnou v zadani.
import { readdir, readFile } from 'node:fs/promises'

const FOLDER = new URL('../../.claude/skills/', import.meta.url)
const MAIN = new URL('apparel-mockup-studio/', FOLDER)
const EXTRA = ['references/fabric-descriptors.md', 'references/prompt-library.md', 'references/quality-checklist.md', 'assets/design-brief-template.md']

/** Claude nesmi cist soubory, proto mu prilohy hlavniho skillu posila most. */
export const readExtras = async () =>
  (await Promise.all(EXTRA.map(async f => `<file path="${f}">\n${await readFile(new URL(f, MAIN), 'utf8')}\n</file>`))).join('\n')

/** Jmeno a popis kazdeho skillu z hlavicky SKILL.md. */
export const listSkills = async () => {
  const names = (await readdir(FOLDER, { withFileTypes: true })).filter(d => d.isDirectory()).map(d => d.name).sort()
  return Promise.all(names.map(async name => {
    const text = (await readFile(new URL(`${name}/SKILL.md`, FOLDER), 'utf8')).replaceAll('\r', '')
    const head = /^---\n([\s\S]*?)\n---/.exec(text)?.[1] ?? ''
    const description = (/^description:\s*>?-?\s*([\s\S]*?)(?=\n\w[\w-]*:|$(?![\s\S]))/m.exec(head)?.[1] ?? '').replace(/\s+/g, ' ').trim()
    return { name, description }
  }))
}
