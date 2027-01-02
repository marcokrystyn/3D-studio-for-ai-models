// První spuštění, knihovna a nastavení.

import * as studio from '../studio.js'
import { $, h, number, sentence, megabytes, ask, action } from './dom.js'
import { openEntry, presetName } from './create.js'

const CLIENTS = { 'claude-code': 'Claude Code', 'claude-desktop': 'Claude Desktop', chatgpt: 'ChatGPT' }

const title = (name, text) => h('header', { class: 'page-head' }, h('h1', {}, name), text ? h('p', {}, text) : null)
const failed = reason => h('p', { class: 'error', role: 'alert' }, sentence(reason.message))

/* ---------- Stahování modelů: běží dál i při přechodu na jinou obrazovku ---------- */

const downloads = new Map() // id → { file, done, total } nebo { error }
const meters = new Map() // id → funkce, která překreslí viditelný ukazatel

studio.on('download-progress', ({ model, file, done, total }) => {
  downloads.set(model, { file, done, total })
  meters.get(model)?.()
})

const download = async (id, refresh) => {
  downloads.set(id, { file: '', done: 0, total: 0 })
  refresh()
  try {
    await studio.downloadModel(id)
    downloads.delete(id)
  } catch (reason) {
    downloads.set(id, { error: reason.message })
  }
  refresh()
}

const meter = id => {
  const bar = h('progress', { max: 1, 'aria-label': 'Download' })
  const text = h('p', { class: 'hint' })
  const draw = () => {
    const d = downloads.get(id)
    if (!d || d.error) return
    if (d.total) bar.value = d.done / d.total
    text.textContent = d.total ? `${d.file}, ${megabytes(d.done / 1e6)} of ${megabytes(d.total / 1e6)}` : 'Starting the download'
  }
  meters.set(id, draw)
  draw()
  return h('div', { class: 'meter' }, bar, text)
}

/** Stav jednoho modelu a co s ním jde dělat. Model s polem blocked se nikdy nenabízí ke stažení. */
const modelRow = (model, { recommended, refresh, removable }) => {
  const state = downloads.get(model.id)
  const running = state && !state.error
  const facts = [model.license, megabytes(model.size_mb)].map(text => h('span', {}, text))
  let side = null
  if (model.blocked) side = h('span', { class: 'state' }, 'Not available')
  else if (running) side = h('span', { class: 'state' }, 'Downloading')
  else if (model.downloaded)
    side = h('span', { class: 'pair' },
      h('span', { class: 'state is-good' }, 'On this computer'),
      removable ? h('button', { type: 'button', class: 'text-link', 'aria-label': `Delete ${model.name}`, onclick: () => remove(model, refresh) }, 'Delete') : null)
  else
    side = h('button', { type: 'button', class: recommended ? 'btn btn-solid' : 'btn btn-line', onclick: () => download(model.id, refresh) },
      state?.error ? 'Continue download' : 'Download')
  return h('li', { class: `item${model.blocked ? ' is-blocked' : ''}` },
    h('div', { class: 'item-main' },
      h('h3', {}, model.name, recommended ? h('span', { class: 'tag' }, 'Best for this computer') : null),
      h('p', { class: 'item-facts' }, facts),
      model.blocked ? h('p', { class: 'hint' }, sentence(model.blocked)) : null,
      running ? meter(model.id) : null,
      state?.error ? h('p', { class: 'error', role: 'alert' }, sentence(state.error)) : null),
    side)
}

const remove = async (model, refresh) => {
  const yes = await ask(`Delete ${model.name}?`, `This frees disk space. To use the model again you would download ${megabytes(model.size_mb)}. Your 3D models stay.`, 'Delete')
  if (!yes) return
  try {
    await studio.deleteModel(model.id)
  } catch (reason) {
    downloads.set(model.id, { error: reason.message })
  }
  refresh()
}

/* ---------- Připojení aplikací s umělou inteligencí ---------- */

const clientRow = client => {
  const out = h('p', { class: 'hint', role: 'status' })
  const name = CLIENTS[client.client] ?? client.client
  const state = h('span', { class: 'state is-good' }, 'Connected')
  // Aplikace bez souboru s nastavením (ChatGPT) připojit nejde, backend místo toho vrátí návod.
  const manual = !client.config
  const label = manual ? 'Show how' : 'Connect'
  const connect = action(label, async () => {
    out.classList.remove('error')
    try {
      out.textContent = sentence(await studio.connectClient(client.client))
      connect.replaceWith(state)
    } catch (reason) {
      out.classList.toggle('error', !manual)
      out.textContent = sentence(reason.message)
    }
  }, { busy: manual ? label : 'Connecting' })
  connect.setAttribute('aria-label', `${label}: ${name}`)
  return h('li', { class: 'item' },
    h('div', { class: 'item-main' },
      h('h3', {}, name),
      client.registered || client.installed || !client.config ? null : h('p', { class: 'hint' }, 'Not found on this computer.'),
      out),
    client.registered ? state : connect)
}

const hardwareText = ({ gpu, ram_mb: ram }) => {
  const memory = `${Math.round(ram / 1024)} GB of memory`
  return gpu ? `${gpu.name} with ${Math.round(gpu.vram_mb / 1024)} GB, ${memory}` : memory
}

/* ---------- První spuštění ---------- */

export const drawSetup = async done => {
  const screen = $('screen-setup')
  const refresh = () => drawSetup(done)
  let state
  try {
    state = await studio.wizard()
  } catch (reason) {
    screen.replaceChildren(title('Welcome to Apparel Studio'), failed(reason))
    return
  }
  const { hardware, model, clients } = state
  const out = h('p', { class: 'error', role: 'alert' })
  const ready = model?.downloaded
  const finish = action(ready || !model ? 'Start creating' : 'Start without pictures', async () => {
    await studio.finishWizard()
    done()
  }, { kind: ready || !model ? 'btn btn-solid' : 'btn btn-line', out })
  screen.replaceChildren(
    title('Welcome to Apparel Studio', 'Turn a picture or a T-shirt pattern into a model for your 3D printer. Everything is computed here, your pictures and models stay on this computer.'),
    h('ol', { class: 'steps' },
      h('li', {},
        h('h2', {}, 'Your computer'),
        h('p', {}, `${hardwareText(hardware)}.`),
        h('p', { class: 'hint' }, model ? `${model.name} ${hardware.backend === 'cuda' ? 'will use the graphics card' : 'will run on the processor'}. One picture takes 10 seconds to 2 minutes.` : sentence(hardware.reason))),
      h('li', {},
        h('h2', {}, 'AI model for pictures'),
        h('p', { class: 'hint' }, 'T-shirt patterns work without it. An interrupted download continues where it stopped.'),
        model ? h('ul', { class: 'list' }, modelRow(model, { recommended: !model.downloaded, refresh })) : h('p', {}, 'No model fits this computer.')),
      h('li', {},
        h('h2', {}, 'Use it from your AI app'),
        h('p', { class: 'hint' }, 'Optional. Your assistant can then create and edit models here when you ask it to.'),
        h('ul', { class: 'list' }, clients.map(clientRow)))),
    h('div', { class: 'page-foot' }, finish, out),
  )
}

/* ---------- Knihovna ---------- */

const when = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit' })

const describe = entry => {
  if (entry.preset === 'tee-pattern') {
    try {
      const { cut = 'regular' } = JSON.parse(entry.source)
      return { name: 'T-shirt pattern', from: `${cut.charAt(0).toUpperCase()}${cut.slice(1)} cut`.replace('Vneck', 'V-neck') }
    } catch { /* starší nebo cizí záznam: stačí název předvolby */ }
  }
  const file = entry.source.split(/[\\/]/).pop()
  // Obrázky uložené přes save_picture mají místo jména otisk.
  return { name: presetName(entry.preset), from: /\.(png|jpe?g|webp|stl|obj|glb|3mf)$/i.test(file) ? file : 'From a picture' }
}

export const drawLibrary = async () => {
  const screen = $('screen-library')
  let entries
  try {
    entries = await studio.library()
  } catch (reason) {
    screen.replaceChildren(title('Library'), failed(reason))
    return
  }
  if (!entries.length) {
    screen.replaceChildren(title('Library', 'Every model you create is kept here on this computer.'),
      h('div', { class: 'empty' }, h('p', {}, 'No models yet.'), h('a', { class: 'btn btn-solid', href: '#create' }, 'Create the first one')))
    return
  }
  // Každá úprava je v knihovně zvlášť. Ukazujeme jen poslední verze, ke starším vede krok zpět.
  const parents = new Set(entries.map(e => e.parent).filter(Boolean))
  const byId = new Map(entries.map(e => [e.id, e]))
  const edits = entry => {
    let n = 0
    for (let e = entry; e?.parent && n < 50; e = byId.get(e.parent)) n++
    return n
  }
  const out = h('p', { class: 'error', role: 'alert' })
  const row = entry => {
    const { name, from } = describe(entry)
    const n = edits(entry)
    const mm = entry.size_mm.map(v => Math.round(v))
    const open = action('Open', async () => {
      await openEntry(entry, entries)
      location.hash = '#create'
    }, { busy: 'Opening', out })
    open.setAttribute('aria-label', `Open ${name}, ${from}, ${mm[2]} mm tall`)
    return h('li', { class: 'item' },
      h('div', { class: 'item-main' },
        h('h3', {}, name),
        h('p', { class: 'item-facts' }, h('span', {}, from), n ? h('span', {}, n === 1 ? '1 edit' : `${n} edits`) : null)),
      h('span', { class: 'item-size' }, `${mm[2]} mm tall`, h('small', {}, `${mm[0]} × ${mm[1]} mm, ${number(entry.triangles)} triangles`)),
      h('time', { class: 'item-time', datetime: new Date(entry.created * 1000).toISOString() }, when.format(entry.created * 1000)),
      open)
  }
  screen.replaceChildren(title('Library', 'Every model you create is kept here on this computer. Open one to edit or save it again.'), out,
    h('ul', { class: 'list' }, entries.filter(e => !parents.has(e.id)).map(row)))
}

/* ---------- Nastavení ---------- */

const section = (name, hint, ...content) => h('section', { class: 'block' }, h('div', { class: 'block-head' }, h('h2', {}, name), h('p', { class: 'hint' }, hint)), h('div', {}, content))

// Backend nastavený kanál nevrací, proto si poslední volbu pamatuje okno. Výchozí je stable.
const channel = {
  get: () => { try { return localStorage.getItem('apparel-channel') ?? 'stable' } catch { return 'stable' } },
  set: value => { try { localStorage.setItem('apparel-channel', value) } catch { /* jen pohodlí, na funkci to nemá vliv */ } },
}

const updates = () => {
  const out = h('div', { role: 'status' })
  const error = h('p', { class: 'error', role: 'alert' })
  const pick = value =>
    h('label', { class: 'choice' },
      h('input', {
        type: 'radio', name: 'channel', value, checked: channel.get() === value,
        onchange: async event => {
          error.textContent = ''
          out.replaceChildren()
          try {
            await studio.setChannel(value)
            channel.set(value)
          } catch (reason) {
            event.target.closest('.choices').querySelector(`[value="${channel.get()}"]`).checked = true
            error.textContent = sentence(reason.message)
          }
        },
      }),
      h('span', { class: 'choice-text' }, value === 'stable' ? 'Stable' : 'Beta', h('small', {}, value === 'stable' ? 'Finished versions only' : 'New features earlier, with more bugs')))

  const check = action('Check for updates', async () => {
    out.replaceChildren()
    const update = await studio.checkUpdate()
    if (!update) return out.replaceChildren(h('p', {}, 'You have the newest version.'))
    const install = action('Install and restart', async () => {
      const bar = h('progress', { max: 1, 'aria-label': 'Update' })
      drawUpdate = ([done, total]) => { if (total) bar.value = done / total }
      out.append(bar)
      try {
        await studio.installUpdate()
      } finally {
        bar.remove()
      }
    }, { kind: 'btn btn-solid', busy: 'Installing', out: error })
    out.replaceChildren(h('p', {}, `Version ${update.version} is available.`), update.notes ? h('p', { class: 'hint notes' }, update.notes) : '', install)
  }, { busy: 'Checking', out: error })

  return [h('div', { class: 'choices', role: 'radiogroup', 'aria-label': 'Update channel' }, pick('stable'), pick('beta')), check, out, error]
}
let drawUpdate = () => {}
studio.on('update-progress', progress => drawUpdate(progress))

const tokens = stats => {
  const items = [['Requests', stats.requests], ['Tokens used', stats.tokens], ['Tokens saved', stats.tokens_saved], ['Without savings', stats.baseline]]
  return h('dl', { class: 'facts facts-wide' }, items.map(([name, value]) => h('div', {}, h('dt', {}, name), h('dd', {}, number(value)))))
}

export const drawSettings = async () => {
  const screen = $('screen-settings')
  // Jedna chyba nesmí schovat ostatní části, proto se každá čte zvlášť.
  const [models, state, skills, stats] = await Promise.allSettled([studio.models(), studio.wizard(), studio.skills(), studio.tokenStats()])
  const part = (result, draw) => (result.status === 'fulfilled' ? draw(result.value) : failed(result.reason))
  const best = state.value?.hardware.selected_model
  screen.replaceChildren(
    title('Settings'),
    section('AI models for pictures', state.value ? `This computer: ${hardwareText(state.value.hardware)}.` : 'Used to turn a picture into a model.',
      part(models, list => h('ul', { class: 'list' },
        [...list].sort((a, b) => Boolean(a.blocked) - Boolean(b.blocked)).map(m => modelRow(m, { recommended: m.id === best, refresh: drawSettings, removable: true }))))),
    section('AI apps', 'A connected assistant can create and edit models here when you ask it to.', part(state, ({ clients }) => h('ul', { class: 'list' }, clients.map(clientRow)))),
    section('Skills', 'Packs that know how to make one kind of product.',
      part(skills, ({ packs, errors }) => [
        h('ul', { class: 'list' }, packs.map(pack => h('li', { class: 'item' },
          h('div', { class: 'item-main' }, h('h3', {}, pack.id), h('p', { class: 'hint' }, sentence(pack.description))),
          h('span', { class: 'state' }, `Version ${pack.version}`)))),
        errors.map(text => h('p', { class: 'error' }, sentence(text))),
      ].flat())),
    section('Token use', 'How much your AI apps read and wrote through Apparel Studio.', part(stats, tokens)),
    section('Updates', 'The app looks for a new version only when you ask.', ...updates()),
  )
}
