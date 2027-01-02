// Náhled modelu: přečte GLB z backendu a ukáže ho na tiskové podložce v milimetrech.
// Vlastní WebGL2 bez knihoven. Kreslí jen při změně, výpočtu modelu tak nebere výkon.

const BED = 220 // mm, podložka z výchozích mezí tisku (crates/engine/src/validate)
const FOV = 0.46
const HOME = { yaw: -0.5, pitch: 0.24, zoom: 1, panX: 0, panY: 0 }

/* ---------- GLB ---------- */

const ARRAYS = { 5121: Uint8Array, 5123: Uint16Array, 5125: Uint32Array, 5126: Float32Array }
const WIDTH = { SCALAR: 1, VEC3: 3, VEC4: 4 }

/** První síť ze souboru. Backend ukládá data těsně za sebe, prokládaná data nečteme. */
export const parseGlb = buffer => {
  const head = new DataView(buffer)
  if (buffer.byteLength < 28 || head.getUint32(0, true) !== 0x46546c67) throw new Error('The preview file could not be read.')
  const jsonLength = head.getUint32(12, true)
  const gltf = JSON.parse(new TextDecoder().decode(new Uint8Array(buffer, 20, jsonLength)))
  const bin = 28 + jsonLength
  const read = index => {
    if (index === undefined) return null
    const a = gltf.accessors[index]
    const view = gltf.bufferViews[a.bufferView]
    const start = bin + (view.byteOffset ?? 0) + (a.byteOffset ?? 0)
    const Type = ARRAYS[a.componentType]
    return new Type(buffer.slice(start, start + a.count * WIDTH[a.type] * Type.BYTES_PER_ELEMENT))
  }
  const { attributes, indices } = gltf.meshes[0].primitives[0]
  const position = read(attributes.POSITION).map(metres => metres * 1000)
  const lo = [Infinity, Infinity, Infinity]
  const hi = [-Infinity, -Infinity, -Infinity]
  for (let i = 0; i < position.length; i++) {
    const axis = i % 3
    if (position[i] < lo[axis]) lo[axis] = position[i]
    if (position[i] > hi[axis]) hi[axis] = position[i]
  }
  return { position, normal: read(attributes.NORMAL), color: read(attributes.COLOR_0), index: read(indices), lo, hi }
}

/* ---------- Matice 4 × 4 po sloupcích ---------- */

const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
const unit = a => a.map(v => v / Math.hypot(...a))

const multiply = (a, b) => {
  const out = new Float32Array(16)
  for (let c = 0; c < 4; c++)
    for (let r = 0; r < 4; r++) for (let k = 0; k < 4; k++) out[c * 4 + r] += a[k * 4 + r] * b[c * 4 + k]
  return out
}

const lookAt = (eye, target, up) => {
  const z = unit(eye.map((v, i) => v - target[i]))
  const x = unit(cross(up, z))
  const y = cross(z, x)
  return [x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -dot(x, eye), -dot(y, eye), -dot(z, eye), 1]
}

/* ---------- Shadery ---------- */

const LIGHT = unit([-0.62, 1, 0.66])

const SHADOW = `
uniform highp sampler2DShadow shadowMap;
in vec4 vShadow;
float lit(float spread) {
  vec3 p = vShadow.xyz * 0.5 + 0.5;
  if (any(lessThan(p, vec3(0))) || any(greaterThan(p, vec3(1)))) return 1.0;
  float sum = 0.0;
  for (int y = -2; y <= 2; y++) for (int x = -2; x <= 2; x++)
    sum += texture(shadowMap, vec3(p.xy + vec2(x, y) * spread, p.z));
  return sum / 25.0;
}`

const MODEL_VS = `#version 300 es
layout(location = 0) in vec3 position;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec4 color;
uniform mat4 camera, light;
uniform vec3 lightDir;
out vec3 vNormal, vColor, vAt;
out vec4 vShadow;
void main() {
  vNormal = normal;
  vColor = color.rgb;
  vAt = position;
  vShadow = light * vec4(position + normal * 0.5, 1);
  gl_Position = camera * vec4(position, 1);
}`

const MODEL_FS = `#version 300 es
precision highp float;
in vec3 vNormal, vColor, vAt;
uniform vec3 eye, lightDir;
out vec4 frag;
${SHADOW}
void main() {
  vec3 n = normalize(vNormal);
  vec3 v = normalize(eye - vAt);
  if (dot(n, v) < -0.25) n = -n;
  float key = max(dot(n, lightDir), 0.0) * lit(0.0011);
  float fill = max(dot(n, normalize(vec3(0.8, 0.25, 0.5))), 0.0);
  vec3 room = mix(vec3(0.15, 0.14, 0.135), vec3(0.36, 0.365, 0.38), n.y * 0.5 + 0.5);
  float edge = pow(1.0 - max(dot(n, v), 0.0), 3.0);
  float gloss = pow(max(dot(n, normalize(lightDir + v)), 0.0), 26.0) * key;
  vec3 c = vColor * (room + vec3(1.12, 1.07, 0.99) * key + 0.16 * fill);
  c += edge * 0.055 + gloss * 0.035;
  frag = vec4(pow(1.0 - exp(-1.35 * c), vec3(1.0 / 2.2)), 1);
}`

const BED_VS = `#version 300 es
uniform mat4 camera, light;
out vec2 vAt;
out vec4 vShadow;
void main() {
  vec2 corner = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0 - 1.0;
  vAt = corner * 420.0;
  vec4 p = vec4(vAt.x, -0.05, vAt.y, 1);
  vShadow = light * p;
  gl_Position = camera * p;
}`

const BED_FS = `#version 300 es
precision highp float;
in vec2 vAt;
uniform float bed, below;
out vec4 frag;
${SHADOW}
float line(vec2 at, float every, float width) {
  vec2 g = abs(fract(at / every - 0.5) - 0.5) * every / fwidth(at);
  return 1.0 - min(min(g.x, g.y) / width, 1.0);
}
void main() {
  vec2 from = abs(vAt) - bed * 0.5;
  float outside = max(from.x, from.y);
  float aa = fwidth(outside);
  float plate = 1.0 - smoothstep(0.0, aa, outside);
  // Jemná mřížka se v dálce ztratí dřív, než začne zrnit.
  float fine = line(vAt, 10.0, 1.0) * (1.0 - smoothstep(2.0, 5.0, fwidth(vAt.x) + fwidth(vAt.y)));
  float ink = max(fine * 0.07, line(vAt, 50.0, 1.1) * 0.13) * plate;
  ink = max(ink, (1.0 - smoothstep(aa * 0.6, aa * 1.5, abs(outside))) * 0.42);
  float light = mix(0.075, 0.0, below) * plate;
  float shade = (1.0 - lit(0.0032)) * (1.0 - below) * mix(0.3, 0.62, plate);
  shade *= 1.0 - smoothstep(150.0, 400.0, length(vAt));
  float glow = (ink * mix(1.0, 0.5, below) + light) * (1.0 - shade);
  frag = vec4(vec3(1.0, 0.975, 0.93) * glow, max(glow, shade));
}`

const DEPTH_FS = `#version 300 es
precision lowp float;
void main() {}`

const SHADOW_SIZE = 1536

const svg = (name, parent, className) => {
  const node = document.createElementNS('http://www.w3.org/2000/svg', name)
  if (className) node.setAttribute('class', className)
  return parent.appendChild(node)
}

/* ---------- Prohlížeč ---------- */

/**
 * @param canvas plátno přes celou scénu
 * @param overlay <svg> nad plátnem, do kterého se kreslí kóty
 * @param insets funkce vracející okraje v px, které zakrývají panely
 */
export const createViewer = (canvas, overlay, insets) => {
  const gl = canvas.getContext('webgl2', { antialias: true, alpha: true, powerPreference: 'low-power' })
  if (!gl) return null

  const reduced = matchMedia('(prefers-reduced-motion: reduce)')
  const goal = { ...HOME }
  const now = { ...HOME }
  let model = null
  let gpu = null
  let frame = 0

  const program = (vs, fs) => {
    const p = gl.createProgram()
    for (const [type, source] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]]) {
      const shader = gl.createShader(type)
      gl.shaderSource(shader, source)
      gl.compileShader(shader)
      gl.attachShader(p, shader)
    }
    gl.linkProgram(p)
    if (!gl.getProgramParameter(p, gl.LINK_STATUS) && !gl.isContextLost())
      throw new Error(gl.getAttachedShaders(p).map(s => gl.getShaderInfoLog(s)).join('\n') || gl.getProgramInfoLog(p))
    const at = name => gl.getUniformLocation(p, name)
    return { p, camera: at('camera'), light: at('light'), eye: at('eye'), lightDir: at('lightDir'), bed: at('bed'), below: at('below') }
  }

  const setup = () => {
    const depth = gl.createTexture()
    gl.bindTexture(gl.TEXTURE_2D, depth)
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.DEPTH_COMPONENT24, SHADOW_SIZE, SHADOW_SIZE)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
    const target = gl.createFramebuffer()
    gl.bindFramebuffer(gl.FRAMEBUFFER, target)
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, depth, 0)
    gl.drawBuffers([gl.NONE])
    gl.readBuffer(gl.NONE)
    gl.enable(gl.DEPTH_TEST)
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
    gpu = {
      target,
      shade: program(MODEL_VS, MODEL_FS),
      bed: program(BED_VS, BED_FS),
      depth: program(MODEL_VS, DEPTH_FS),
      empty: gl.createVertexArray(),
      mesh: null,
      buffers: [],
    }
  }

  const upload = () => {
    if (gpu.mesh) gl.deleteVertexArray(gpu.mesh)
    gpu.buffers.forEach(buffer => gl.deleteBuffer(buffer))
    gpu.buffers = []
    gpu.mesh = null
    if (!model) return
    gpu.mesh = gl.createVertexArray()
    gl.bindVertexArray(gpu.mesh)
    const put = (target, data) => {
      const buffer = gl.createBuffer()
      gpu.buffers.push(buffer)
      gl.bindBuffer(target, buffer)
      gl.bufferData(target, data, gl.STATIC_DRAW)
    }
    const attribute = (slot, data, size, type, normalized) => {
      put(gl.ARRAY_BUFFER, data)
      gl.enableVertexAttribArray(slot)
      gl.vertexAttribPointer(slot, size, type, normalized, 0, 0)
    }
    attribute(0, model.position, 3, gl.FLOAT, false)
    attribute(1, model.normal, 3, gl.FLOAT, false)
    if (model.color) attribute(2, model.color, 4, model.color instanceof Uint16Array ? gl.UNSIGNED_SHORT : gl.UNSIGNED_BYTE, true)
    else gl.vertexAttrib4f(2, 0.62, 0.61, 0.59, 1)
    put(gl.ELEMENT_ARRAY_BUFFER, model.index)
    gl.bindVertexArray(null)
  }

  /* ---------- Kamera ---------- */

  const camera = () => {
    const w = canvas.clientWidth || 1
    const h = canvas.clientHeight || 1
    const edge = insets()
    const free = { w: Math.max(w - edge.left - edge.right, 80) / w, h: Math.max(h - edge.top - edge.bottom, 80) / h }
    const size = model ? model.hi.map((v, i) => v - model.lo[i]) : [BED, 60, BED]
    const half = Math.hypot(size[0], size[2]) / 2
    const tan = Math.tan(FOV / 2)
    const fit = Math.max((size[1] * 0.68) / (tan * free.h), (half * 1.3) / (tan * (w / h) * free.w)) + half
    const distance = fit / now.zoom
    const [sy, cy, sp, cp] = [Math.sin(now.yaw), Math.cos(now.yaw), Math.sin(now.pitch), Math.cos(now.pitch)]
    const right = [cy, 0, -sy]
    const up = [-sy * sp, cp, -cy * sp]
    const middle = [0, size[1] / 2, 0]
    const target = middle.map((v, i) => v + right[i] * now.panX * half + up[i] * now.panY * size[1] * 0.5)
    const eye = [target[0] + distance * sy * cp, target[1] + distance * sp, target[2] + distance * cy * cp]
    const near = Math.max(distance - 700, distance * 0.02)
    const far = distance + 900
    const f = 1 / tan
    // Střed záběru je uprostřed místa, které nezakrývají panely.
    const cx = (edge.left - edge.right) / w
    const cyy = (edge.bottom - edge.top) / h
    const lens = [f / (w / h), 0, 0, 0, 0, f, 0, 0, -cx, -cyy, (far + near) / (near - far), -1, 0, 0, (2 * far * near) / (near - far), 0]
    return { matrix: multiply(lens, lookAt(eye, target, [0, 1, 0])), eye, right, size, w, h }
  }

  const lightMatrix = size => {
    const r = Math.hypot(...size) / 2 + 4
    const at = [0, size[1] / 2, 0]
    const reach = r * 2.4 // stín dopadá na podložku i mimo model
    const ortho = [1 / reach, 0, 0, 0, 0, 1 / reach, 0, 0, 0, 0, -1 / (r * 4), 0, 0, 0, 0, 1]
    return multiply(ortho, lookAt(at.map((v, i) => v + LIGHT[i]), at, [0, 1, 0]))
  }

  /* ---------- Kóty ---------- */

  const marks = ['height', 'width', 'depth'].map(() => {
    const g = svg('g', overlay, 'mark')
    return { g, line: svg('path', g), text: svg('text', g) }
  })

  const drawMarks = view => {
    const project = p => {
      const m = view.matrix
      const q = [0, 1, 3].map(r => m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r])
      return [((q[0] / q[2]) * 0.5 + 0.5) * view.w, (0.5 - (q[1] / q[2]) * 0.5) * view.h]
    }
    const [sx, sy, sz] = view.size
    const gap = Math.max(...view.size) * 0.07
    // Výška stojí vždy vlevo od modelu, šířka a hloubka leží u hran blíž ke kameře.
    const reach = (Math.abs(view.right[0]) * sx + Math.abs(view.right[2]) * sz) / 2 + gap
    const left = view.right.map(v => -v * reach)
    const nearZ = Math.sign(view.eye[2] || 1) * (sz / 2 + gap)
    const nearX = Math.sign(view.eye[0] || 1) * (sx / 2 + gap)
    const ends = [
      [[left[0], 0, left[2]], [left[0], sy, left[2]], sy],
      [[-sx / 2, 0, nearZ], [sx / 2, 0, nearZ], sx],
      [[nearX, 0, -sz / 2], [nearX, 0, sz / 2], sz],
    ]
    marks.forEach(({ g, line, text }, i) => {
      const [a, b, mm] = ends[i]
      const [p, q] = [project(a), project(b)]
      const length = Math.hypot(q[0] - p[0], q[1] - p[1])
      const flat = i > 0 && now.pitch < 0.02
      const shown = Boolean(model) && length > 34 && !flat
      g.classList.toggle('is-off', !shown)
      if (!shown) return
      const n = [-(q[1] - p[1]) / length, (q[0] - p[0]) / length]
      const tick = ([x, y]) => `M${x - n[0] * 4} ${y - n[1] * 4}L${x + n[0] * 4} ${y + n[1] * 4}`
      line.setAttribute('d', `M${p}L${q}${tick(p)}${tick(q)}`)
      const [mx, my] = [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2]
      // Popisek vždy na vnější straně kóty, aby neležel na čáře ani na modelu.
      const beside = i === 0 ? -1 : i === 2 ? Math.sign(mx - project([0, 0, 0])[0]) : 0
      text.setAttribute('x', mx + beside * 10)
      text.setAttribute('y', my + (i === 0 ? 4 : i === 1 ? 20 : 14))
      text.setAttribute('text-anchor', ['end', 'middle', 'start'][beside + 1])
      text.textContent = `${Math.round(mm * 10) / 10} mm`
    })
  }

  /* ---------- Kreslení ---------- */

  const draw = () => {
    if (gl.isContextLost()) return
    const ratio = Math.min(devicePixelRatio || 1, 2)
    const [w, h] = [Math.round(canvas.clientWidth * ratio), Math.round(canvas.clientHeight * ratio)]
    if (!w || !h) return
    if (canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height] = [w, h]
    const view = camera()
    const light = lightMatrix(view.size)

    gl.bindFramebuffer(gl.FRAMEBUFFER, gpu.target)
    gl.viewport(0, 0, SHADOW_SIZE, SHADOW_SIZE)
    gl.clear(gl.DEPTH_BUFFER_BIT)
    if (gpu.mesh) {
      gl.enable(gl.POLYGON_OFFSET_FILL)
      gl.polygonOffset(2, 4)
      gl.useProgram(gpu.depth.p)
      gl.uniformMatrix4fv(gpu.depth.camera, false, light)
      gl.bindVertexArray(gpu.mesh)
      gl.drawElements(gl.TRIANGLES, model.index.length, model.indexType, 0)
      gl.disable(gl.POLYGON_OFFSET_FILL)
    }

    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
    gl.viewport(0, 0, w, h)
    gl.clearColor(0, 0, 0, 0)
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT)
    for (const { p, camera: c, light: l, eye, lightDir, bed, below } of [gpu.shade, gpu.bed]) {
      gl.useProgram(p)
      gl.uniformMatrix4fv(c, false, view.matrix)
      gl.uniformMatrix4fv(l, false, light)
      gl.uniform3fv(eye, view.eye)
      gl.uniform3fv(lightDir, LIGHT)
      gl.uniform1f(bed, BED)
      gl.uniform1f(below, view.eye[1] < 0 ? 1 : 0)
    }
    if (gpu.mesh) {
      gl.useProgram(gpu.shade.p)
      gl.bindVertexArray(gpu.mesh)
      gl.drawElements(gl.TRIANGLES, model.index.length, model.indexType, 0)
    }
    gl.enable(gl.BLEND)
    gl.useProgram(gpu.bed.p)
    gl.bindVertexArray(gpu.empty)
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4)
    gl.disable(gl.BLEND)
    gl.bindVertexArray(null)
    drawMarks(view)
  }

  const step = () => {
    frame = 0
    let moving = false
    for (const key in goal) {
      const rest = goal[key] - now[key]
      if (reduced.matches || Math.abs(rest) < 0.0008) now[key] = goal[key]
      else {
        now[key] += rest * 0.2
        moving = true
      }
    }
    draw()
    if (moving) redraw()
  }
  const redraw = () => { frame ||= requestAnimationFrame(step) }

  const move = change => {
    Object.assign(goal, change)
    goal.pitch = Math.min(1.5, Math.max(-1.2, goal.pitch))
    goal.zoom = Math.min(8, Math.max(0.35, goal.zoom))
    goal.panX = Math.min(1.2, Math.max(-1.2, goal.panX))
    goal.panY = Math.min(1.2, Math.max(-1.2, goal.panY))
    redraw()
  }
  const zoom = factor => move({ zoom: goal.zoom * factor })
  const reset = () => move({ ...HOME, yaw: HOME.yaw + Math.round((goal.yaw - HOME.yaw) / (2 * Math.PI)) * 2 * Math.PI })

  /* ---------- Ovládání: myš, prsty, klávesnice ---------- */

  const pointers = new Map()
  const spread = () => {
    const [a, b] = [...pointers.values()]
    return Math.hypot(a.x - b.x, a.y - b.y)
  }
  canvas.addEventListener('pointerdown', event => {
    canvas.setPointerCapture(event.pointerId)
    pointers.set(event.pointerId, { x: event.clientX, y: event.clientY })
    canvas.classList.add('is-held')
  })
  canvas.addEventListener('pointermove', event => {
    const last = pointers.get(event.pointerId)
    if (!last) return
    const [dx, dy] = [event.clientX - last.x, event.clientY - last.y]
    const before = pointers.size === 2 ? spread() : 0
    Object.assign(last, { x: event.clientX, y: event.clientY })
    if (before) return zoom(spread() / before)
    if (event.shiftKey || event.buttons & 2) move({ panX: goal.panX - dx / 220 / goal.zoom, panY: goal.panY + dy / 220 / goal.zoom })
    else move({ yaw: goal.yaw - dx * 0.008, pitch: goal.pitch + dy * 0.008 })
  })
  for (const type of ['pointerup', 'pointercancel'])
    canvas.addEventListener(type, event => {
      pointers.delete(event.pointerId)
      if (!pointers.size) canvas.classList.remove('is-held')
    })
  canvas.addEventListener('contextmenu', event => event.preventDefault())
  canvas.addEventListener('dblclick', reset)
  canvas.addEventListener('wheel', event => {
    event.preventDefault()
    zoom(Math.exp(-event.deltaY * (event.deltaMode ? 0.05 : 0.0014)))
  }, { passive: false })
  canvas.addEventListener('keydown', event => {
    if (event.ctrlKey || event.metaKey || event.altKey) return
    const turn = event.shiftKey ? { x: 'panX', y: 'panY', by: 0.12 } : { x: 'yaw', y: 'pitch', by: 0.16 }
    const keys = {
      ArrowLeft: () => move({ [turn.x]: goal[turn.x] - turn.by }),
      ArrowRight: () => move({ [turn.x]: goal[turn.x] + turn.by }),
      ArrowUp: () => move({ [turn.y]: goal[turn.y] + turn.by }),
      ArrowDown: () => move({ [turn.y]: goal[turn.y] - turn.by }),
      '+': () => zoom(1.2),
      '=': () => zoom(1.2),
      '-': () => zoom(1 / 1.2),
      0: reset,
    }
    if (!keys[event.key]) return
    event.preventDefault()
    keys[event.key]()
  })

  canvas.addEventListener('webglcontextlost', event => event.preventDefault())
  canvas.addEventListener('webglcontextrestored', () => {
    setup()
    upload()
    redraw()
  })
  new ResizeObserver(redraw).observe(canvas)

  setup()
  redraw()

  return {
    /** Ukáže model. Nový přijede do záběru, po úpravě zůstane pohled, jaký byl. */
    show(buffer, { keepView = false } = {}) {
      model = parseGlb(buffer)
      model.indexType = { 1: gl.UNSIGNED_BYTE, 2: gl.UNSIGNED_SHORT, 4: gl.UNSIGNED_INT }[model.index.BYTES_PER_ELEMENT]
      upload()
      if (!keepView) {
        Object.assign(goal, HOME)
        Object.assign(now, HOME, { yaw: HOME.yaw - 0.9, zoom: 0.86 })
      }
      redraw()
    },
    clear() {
      model = null
      upload()
      redraw()
    },
    zoom,
    reset,
    redraw,
  }
}
