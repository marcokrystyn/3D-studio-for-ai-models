// Optické pozadí landing page: jedno plátno WebGL2 za obsahem (shader je v optics.glsl.js).
// Bez WebGL2 nebo bez grafické karty zůstane původní stěna a sklo z workspace.css.
//
// Plátno leží v dokumentu, ne v okně, a před každým snímkem se dorovná k rolování. Panely a jejich
// lom světla se proto při rolování nikdy nerozejdou, i když se snímek opozdí.

import { FRAGMENT, MAX_GLASS, VERTEX } from './optics.glsl.js'

const reduced = matchMedia('(prefers-reduced-motion: reduce)')
const coarse = matchMedia('(pointer: coarse)')

const OVER = 120 // o kolik plátno přesahuje okno nahoře a dole
const QUALITY = [1.5, 1, 0.75, 0.5] // zobrazovacích bodů na CSS pixel

// Čím důležitější prvek, tím silnější sklo.
const GLASS = [
  { select: '.console', radius: 10, bevel: 20, frost: 0.34 },
  { select: '.plate .photo', radius: 6, bevel: 16, frost: 0.22 },
  { select: '.gallery-photo', radius: 6, bevel: 14, frost: 0.22 },
  { select: '.final', radius: 8, bevel: 20, frost: 0.22 },
]

const ease = (from, to, rate, dt) => from + (to - from) * (1 - Math.exp(-rate * dt))

export const initOptics = () => {
  const root = document.documentElement
  const holder = document.createElement('div')
  holder.className = 'optics'
  holder.setAttribute('aria-hidden', 'true')
  const canvas = document.createElement('canvas')
  holder.append(canvas)
  const gl = canvas.getContext('webgl2', {
    alpha: false,
    antialias: false,
    depth: false,
    powerPreference: 'high-performance',
    failIfMajorPerformanceCaveat: true,
  })
  if (!gl) return
  document.body.prepend(holder)

  /* ---------- Shader ---------- */

  let program = null
  let at = {}
  let parallel = null
  const compile = () => {
    // Po obnovení kontextu se rozšíření musí vyžádat znovu.
    parallel = gl.getExtension('KHR_parallel_shader_compile')
    program = gl.createProgram()
    for (const [type, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]]) {
      const shader = gl.createShader(type)
      gl.shaderSource(shader, source)
      gl.compileShader(shader)
      gl.attachShader(program, shader)
      gl.deleteShader(shader)
    }
    gl.linkProgram(program)
  }
  /** Překlad běží na pozadí, stránka na něj nečeká. */
  const isReady = () => !parallel || gl.getProgramParameter(program, parallel.COMPLETION_STATUS_KHR)
  const connect = () => {
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      const problem = gl.getAttachedShaders(program).map(shader => gl.getShaderInfoLog(shader)).join('\n')
      console.warn(`Optické pozadí se nepodařilo spustit, zůstává jednodušší verze. ${problem}`)
      return false
    }
    gl.useProgram(program)
    at = {}
    const count = gl.getProgramParameter(program, gl.ACTIVE_UNIFORMS)
    for (let i = 0; i < count; i++) {
      const name = gl.getActiveUniform(program, i).name.replace('[0]', '')
      at[name] = gl.getUniformLocation(program, name)
    }
    return true
  }

  /* ---------- Rozměry ---------- */

  const hero = document.getElementById('scene')
  const nav = document.getElementById('nav')
  const glasses = GLASS.flatMap(({ select, ...kind }) =>
    [...document.querySelectorAll(select)].map(node => ({
      ...kind, node, gate: node.closest('[data-reveal]'), x: 0, y: 0, w: 0, h: 0, active: 0, wanted: 0, here: 0,
    })),
  )
  const rects = new Float32Array(MAX_GLASS * 4)
  const looks = new Float32Array(MAX_GLASS * 4)
  const frosts = new Float32Array(MAX_GLASS)

  let quality = coarse.matches || navigator.hardwareConcurrency <= 4 ? 1 : 0
  let scale = 1
  let width = 0
  let height = 0
  let heroHeight = 0
  let dirty = true // rozměry se mají přeměřit před dalším snímkem

  const measure = () => {
    dirty = false
    width = holder.clientWidth
    height = canvas.clientHeight
    heroHeight = hero.offsetTop + hero.offsetHeight
    scale = Math.min(window.devicePixelRatio || 1, QUALITY[quality])
    const w = Math.round(width * scale)
    const h = Math.round(height * scale)
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w
      canvas.height = h
      gl.viewport(0, 0, w, h)
    }
    // Poloha v rozvržení, bez posunů z animací příchodu.
    for (const glass of glasses) {
      let x = 0
      let y = 0
      for (let node = glass.node; node; node = node.offsetParent) {
        x += node.offsetLeft
        y += node.offsetTop
      }
      const strip = glass.node.closest('.gallery')
      glass.w = glass.node.offsetWidth / 2
      glass.h = glass.node.offsetHeight / 2
      glass.x = x - (strip ? strip.scrollLeft : 0) + glass.w
      glass.y = y + glass.h
    }
  }

  /* ---------- Kurzor a dotek ---------- */

  // Kurzor je uložený vůči oknu, při rolování tedy zůstává na místě.
  const pointer = { x: 0, y: 0, toX: 0, toY: 0, slowX: 0, slowY: 0, power: 0, moved: -1e9 }
  const pulse = { x: 0, y: 0, start: -1e9, power: 0 }
  let sunX = 0
  let sunY = 0

  const ping = (x, y, power) => {
    pulse.x = x
    pulse.y = y + window.scrollY
    pulse.start = performance.now()
    pulse.power = power
  }

  const life = new AbortController()
  const on = (target, type, handler) => target.addEventListener(type, handler, { passive: true, signal: life.signal })

  const follow = event => {
    // Po pauze se vlnění rozběhne u kurzoru, nepřiletí z místa, kde skončilo.
    if (pointer.power < 0.02) {
      pointer.x = pointer.slowX = event.clientX
      pointer.y = pointer.slowY = event.clientY
    }
    pointer.toX = event.clientX
    pointer.toY = event.clientY
    pointer.moved = performance.now()
  }
  on(window, 'pointermove', follow)
  on(window, 'pointerdown', event => {
    follow(event)
    ping(event.clientX, event.clientY, event.pointerType === 'mouse' ? 0.75 : 1)
  })
  on(root, 'pointerleave', () => (pointer.moved = -1e9))

  for (const glass of glasses) {
    on(glass.node, 'pointerenter', () => (glass.wanted = 1))
    on(glass.node, 'pointerleave', () => (glass.wanted = glass.node.matches(':focus-within') ? 0.6 : 0))
    on(glass.node, 'focusin', () => (glass.wanted = Math.max(glass.wanted, 0.6)))
    on(glass.node, 'focusout', () => (glass.wanted = glass.node.matches(':hover') ? 1 : 0))
    // Změna z klávesnice sklo rozvlní stejně jako kliknutí.
    on(glass.node, 'change', event => {
      if (performance.now() - pulse.start < 500) return
      const box = event.target.getBoundingClientRect()
      ping(box.left + box.width / 2, box.top + box.height / 2, 0.75)
    })
  }

  const remeasure = () => {
    dirty = true
    if (reduced.matches) still()
  }
  const sizes = new ResizeObserver(remeasure)
  sizes.observe(document.body)
  sizes.observe(holder)
  glasses.forEach(glass => sizes.observe(glass.node))
  on(window, 'resize', remeasure)
  const strip = document.querySelector('.gallery')
  if (strip) on(strip, 'scroll', remeasure)

  /* ---------- Snímek ---------- */

  let time = 20 // vlnění začíná rozběhnuté, ne z rovných čar
  let age = 0
  let lastTop = -1

  const draw = () => {
    if (dirty) measure()
    const scroll = window.scrollY
    const top = Math.round(scroll) - OVER
    if (top !== lastTop) {
      canvas.style.transform = `translate3d(0, ${top}px, 0)`
      lastTop = top
    }
    let count = 0
    for (const glass of glasses) {
      if (count === MAX_GLASS) break
      if (glass.here < 0.004 || glass.y + glass.h + 100 < top || glass.y - glass.h - 20 > top + height) continue
      rects.set([glass.x, glass.y, glass.w, glass.h], count * 4)
      looks.set([glass.radius, glass.bevel, glass.active, glass.here], count * 4)
      frosts[count] = glass.frost
      count += 1
    }
    gl.uniform2f(at.uSize, canvas.width, canvas.height)
    gl.uniform1f(at.uScale, scale)
    gl.uniform1f(at.uTop, top)
    gl.uniform1f(at.uScroll, scroll)
    gl.uniform1f(at.uTime, time)
    gl.uniform1f(at.uIntro, Math.min(1, age / 2.2) ** 0.7)
    gl.uniform2f(at.uHero, width, heroHeight)
    gl.uniform2f(at.uSun, sunX, sunY)
    // Na úzké obrazovce leží text přímo ve světle z okna, proto je slabší.
    gl.uniform1f(at.uSunLevel, width > 1000 ? 1 : 0.5)
    gl.uniform3f(at.uPointer, pointer.x, pointer.y + scroll, pointer.power)
    gl.uniform2f(at.uWake, (pointer.x - pointer.slowX) * 0.42, (pointer.y - pointer.slowY) * 0.42)
    const since = (performance.now() - pulse.start) / 1000
    gl.uniform4f(at.uPulse, pulse.x, pulse.y, since, since < 2.4 ? pulse.power * Math.exp(-since * 1.7) * Math.min(1, since * 8) : 0)
    gl.uniform1i(at.uCount, count)
    gl.uniform4fv(at.uRect, rects)
    gl.uniform4fv(at.uGlass, looks)
    gl.uniform1fv(at.uFrost, frosts)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
  }

  const advance = (dt, now) => {
    age += dt
    time += dt
    const awake = now - pointer.moved < 1400
    pointer.power = ease(pointer.power, awake ? 1 : 0, awake ? 3.2 : 0.9, dt)
    pointer.x = ease(pointer.x, pointer.toX, 7, dt)
    pointer.y = ease(pointer.y, pointer.toY, 7, dt)
    pointer.slowX = ease(pointer.slowX, pointer.x, 3.2, dt)
    pointer.slowY = ease(pointer.slowY, pointer.y, 3.2, dt)
    sunX = ease(sunX, pointer.power * (pointer.x / width - 0.5) * -22, 2, dt)
    sunY = ease(sunY, pointer.power * (pointer.y / window.innerHeight - 0.5) * -12, 2, dt)
    for (const glass of glasses) {
      const present = glass.gate ? glass.gate.classList.contains('is-in') : age > 0.5
      glass.here = ease(glass.here, present ? 1 : 0, 2.6, dt)
      glass.active = ease(glass.active, glass.wanted, 5, dt)
    }
  }

  /* ---------- Smyčka a úspora výkonu ---------- */

  let frame = 0
  let drawn = 0
  let seen = 0
  let lastScroll = -1
  let slow = 0
  let samples = 0

  /** Když počítač nestíhá, ubere se rozlišení plátna. Text a oblečení se to netýká. */
  const watch = gap => {
    if (age < 1.5 || gap > 250) return
    slow += gap
    samples += 1
    if (samples < 50) return
    if (slow / samples > 23 && quality < QUALITY.length - 1) {
      quality += 1
      dirty = true
    }
    slow = samples = 0
  }

  const loop = now => {
    frame = requestAnimationFrame(loop)
    watch(now - seen)
    seen = now
    const scrolled = window.scrollY !== lastScroll
    const busy = pointer.power > 0.03 || now - pointer.moved < 200 || now - pulse.start < 2400 || age < 3
    // Při rolování se kreslí každý snímek, při pohybu myši 60× a v klidu 30× za sekundu.
    if (!scrolled && now - drawn < (busy ? 15 : 31)) return
    lastScroll = window.scrollY
    advance(Math.min((now - drawn) / 1000, 0.05), now)
    drawn = now
    draw()
  }

  /** Nehybná verze pro prefers-reduced-motion: překreslí se jen při rolování a změně velikosti. */
  let waiting = 0
  const still = () => {
    if (waiting || !at.uTime) return
    waiting = requestAnimationFrame(() => {
      waiting = 0
      age = 10
      time = 20
      pointer.power = sunX = sunY = 0
      pulse.start = -1e9
      glasses.forEach(glass => Object.assign(glass, { here: 1, active: 0 }))
      draw()
    })
  }
  on(window, 'scroll', () => reduced.matches && still())

  const start = () => {
    cancelAnimationFrame(frame)
    root.classList.add('has-optics')
    measure()
    if (reduced.matches) return still()
    seen = drawn = performance.now()
    frame = requestAnimationFrame(loop)
  }
  on(reduced, 'change', start)

  const begin = () => {
    compile()
    const wait = () => {
      if (gl.isContextLost()) return
      if (!isReady()) return void (frame = requestAnimationFrame(wait))
      if (connect()) start()
      else stop()
    }
    wait()
  }

  const stop = () => {
    cancelAnimationFrame(frame)
    root.classList.remove('has-optics')
    life.abort()
    sizes.disconnect()
    holder.remove()
    gl.getExtension('WEBGL_lose_context')?.loseContext()
  }

  // Grafický ovladač může kontext zahodit (uspání, aktualizace): mezitím je vidět verze z CSS.
  canvas.addEventListener('webglcontextlost', event => {
    event.preventDefault()
    cancelAnimationFrame(frame)
    root.classList.remove('has-optics')
  }, { signal: life.signal })
  on(canvas, 'webglcontextrestored', begin)
  // Stránku odloženou pro tlačítko Zpět nechat být, jinak uklidit.
  window.addEventListener('pagehide', event => event.persisted || stop(), { signal: life.signal })

  // Lesk na spodní hraně navigace jde za kurzorem.
  on(window, 'pointermove', event => nav.style.setProperty('--glint', `${event.clientX}px`))

  begin()
}
