// Kostra obrazovky 3D modelů: přepínání podle adresy za #, první spuštění a stav práce v liště.

import * as studio from '../studio.js'
import { $ } from './dom.js'
import { initCreate, syncModelNotice } from './create.js'
import { drawLibrary, drawSettings, drawSetup } from './screens.js'

const SCREENS = { create: syncModelNotice, library: drawLibrary, settings: drawSettings }
let setup = false
let current = null
let jobText = null

const drawBarJob = () => {
  $('bar-job').hidden = !jobText || current === 'create'
  $('bar-job').textContent = jobText ?? ''
}

const route = () => {
  const wanted = location.hash.slice(1)
  const name = setup ? 'setup' : SCREENS[wanted] ? wanted : 'create'
  const moved = current !== null && current !== name
  current = name
  for (const id of ['create', 'setup', 'library', 'settings']) $(`screen-${id}`).hidden = id !== name
  $('tabs').hidden = setup
  for (const link of $('tabs').children) {
    if (link.hash === `#${name}`) link.setAttribute('aria-current', 'page')
    else link.removeAttribute('aria-current')
  }
  drawBarJob()
  if (moved) scrollTo(0, 0)
  if (setup) drawSetup(() => {
    setup = false
    route()
  })
  else SCREENS[name]()
}

$('bar-sample').hidden = !studio.IS_SAMPLE

try {
  setup = !(await studio.wizard()).done
} catch {
  // Průvodce není nutný k práci, jeho chyba nesmí zavřít cestu k modelům.
}
addEventListener('hashchange', route)
route()
await initCreate(text => {
  jobText = text
  drawBarJob()
})
