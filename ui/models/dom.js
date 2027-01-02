// Stavba prvků bez innerHTML: text z backendu se vždy vloží jako text, nikdy jako HTML.

export const $ = id => document.getElementById(id)

/** h('p', { class: 'hint' }, 'text', jinýPrvek). Vlastnosti s on… jsou posluchače, false a null se vynechá. */
export const h = (tag, props = {}, ...children) => {
  const node = document.createElement(tag)
  for (const [name, value] of Object.entries(props)) {
    if (value === false || value === null || value === undefined) continue
    if (name.startsWith('on')) node.addEventListener(name.slice(2), value)
    else node.setAttribute(name, value === true ? '' : value)
  }
  node.append(...children.flat().filter(child => child !== null && child !== undefined && child !== false))
  return node
}

export const number = value => Math.round(value).toLocaleString('en-US')

/** Backend hlásí chyby větami s malým písmenem na začátku. */
export const sentence = text => {
  const t = String(text).trim()
  const s = t.charAt(0).toUpperCase() + t.slice(1)
  return /[.!?]$/.test(s) ? s : `${s}.`
}

export const megabytes = mb => (mb >= 1000 ? `${(mb / 1000).toFixed(1)} GB` : `${mb < 1 ? mb.toFixed(1) : Math.round(mb)} MB`)

/** Potvrzení nevratné akce. Vrátí true jen po souhlasu. */
export const ask = (title, text, yes) => {
  const dialog = $('ask')
  $('ask-title').textContent = title
  $('ask-text').textContent = text
  $('ask-yes').textContent = yes
  dialog.returnValue = 'no'
  dialog.showModal()
  return new Promise(done => dialog.addEventListener('close', () => done(dialog.returnValue === 'yes'), { once: true }))
}

/** Tlačítko, které se po dobu práce zamkne a chybu vypíše do zadaného místa. */
export const action = (label, run, { kind = 'btn btn-line', busy = label, out } = {}) => {
  const button = h('button', { type: 'button', class: kind }, label)
  button.addEventListener('click', async () => {
    button.disabled = true
    button.textContent = busy
    if (out) out.textContent = ''
    try {
      await run(button)
    } catch (error) {
      if (out) out.textContent = sentence(error.message)
    } finally {
      button.disabled = false
      button.textContent = label
    }
  })
  return button
}
