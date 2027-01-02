// Shader pozadí: stěna ateliéru pokrytá jemnými skleněnými vlákny a panely z kouřového skla,
// které ta vlákna opravdu lámou. Všechny délky jsou v CSS pixelech dokumentu.

export const MAX_GLASS = 8

export const VERTEX = `#version 300 es
void main() {
  // Jeden trojúhelník přes celé plátno.
  vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
  gl_Position = vec4(p * 2. - 1., 0., 1.);
}`

export const FRAGMENT = `#version 300 es
precision highp float;
out vec4 color;

uniform vec2 uSize;      // plátno v zobrazovacích bodech
uniform float uScale;    // zobrazovací body na CSS pixel
uniform float uTop;      // kde v dokumentu plátno začíná
uniform float uScroll;
uniform float uTime;
uniform float uIntro;    // 0 až 1: vyjde světlo
uniform vec2 uHero;      // šířka a výška úvodní scény
uniform vec2 uSun;       // posun světla z okna
uniform float uSunLevel;
uniform vec3 uPointer;   // poloha a síla
uniform vec2 uWake;      // setrvačnost: kam kurzor látku táhne
uniform vec4 uPulse;     // poloha, stáří v s, síla
uniform int uCount;
uniform vec4 uRect[${MAX_GLASS}];   // střed a poloviční rozměry
uniform vec4 uGlass[${MAX_GLASS}];  // zaoblení, šířka broušené hrany, aktivita, přítomnost
uniform float uFrost[${MAX_GLASS}];

const vec3 SILVER = vec3(.93, .955, 1.);
const mat2 TILT = mat2(.927, -.375, .375, .927); // sklon vláken proti vodorovné

// Opačný přechod z 1 na 0 (smoothstep s prohozenými mezemi není v GLSL definovaný).
float fade(float from, float to, float x) { return 1. - smoothstep(from, to, x); }

float hash(float n) { return fract(sin(n * 127.1) * 43758.5453); }

float box(vec2 q, vec2 half_, float r) {
  vec2 w = abs(q) - half_ + r;
  return length(max(w, 0.)) + min(max(w.x, w.y), 0.) - r;
}

/* ---------- Pohyb materiálu kolem kurzoru ---------- */

vec2 disturb(vec2 p) {
  vec2 a = p - uPointer.xy;
  float r2 = dot(a, a);
  float near = exp(-r2 / 48000.);
  float r = sqrt(r2) + 1.;
  vec2 moved = p - a * near * .3 * uPointer.z - uWake * near;
  moved += a / r * sin(r * .026 - uTime * 2.2) * 9. * exp(-r2 / 130000.) * uPointer.z;
  if (uPulse.w > .001) {
    vec2 b = p - uPulse.xy;
    float d = length(b) + 1.;
    float ring = d - uPulse.z * 520.;
    moved += b / d * sin(ring * .045) * exp(-ring * ring / 7000.) * 20. * uPulse.w;
  }
  return moved;
}

/* ---------- Jedna vrstva vláken ---------- */

// Vlákna jsou vrstevnice zvlněné plochy. Sklon plochy se počítá spolu s ní (řetízkové pravidlo),
// takže tloušťka čáry i směr vlákna jsou přesné a nic se netřepí.
float strands(vec2 q, vec3 light, float density, float seed, float soften) {
  float t = uTime;
  vec2 s = q, dx = vec2(1., 0.), dy = vec2(0., 1.);
  float a;
  a = s.x * 1.9 + t * .085 + seed;             s.y += .23 * sin(a);  dy += .437 * cos(a) * dx;
  a = s.y * 2.9 - t * .07 + seed * 1.7;        s.x += .17 * sin(a);  dx += .493 * cos(a) * dy;
  a = s.x * 5.3 + t * .12 + seed * 2.3;        s.y += .062 * sin(a); dy += .329 * cos(a) * dx;
  a = s.x * 12. - t * .16 + seed * 3.1;        s.y += .011 * sin(a); dy += .132 * cos(a) * dx;

  float slope = length(dy);
  float u = s.y * density;
  float width = max(slope * density / 1000. / min(uScale, 1.25) * 1.1, soften);
  float id = floor(u);
  float h = hash(id + seed * 17.), k = hash(id * 1.7 + seed * 31.);
  float core = (.26 + .5 * k * k) * slope * density / 1000.; // poloviční tloušťka vlákna v px
  float dist = abs(fract(u) - .5 - (h - .5) * .5);
  float line = clamp((core + width * .5 - dist) / width, 0., 1.) * min(1., 2. * core / width);
  // Kolem silnějších vláken je slabá záře, jako když světlo prosakuje ven ze skla.
  line += exp(-dist * 9.) * k * k * .1;
  line = mix(line, 2. * core * .8 + .03, smoothstep(.5, 1.1, width));

  // Světlo putuje uvnitř vlákna, každým jinak rychle.
  float run = .5 + .5 * sin(s.x * (2.2 + 2.6 * k) - t * (.18 + .4 * h) + h * 43.);
  run *= run; run *= run;

  // Anizotropní odlesk jako na vlasu: svítí tam, kde je vlákno kolmé ke světlu.
  vec2 along = vec2(dy.y, -dy.x) / slope;
  vec3 halfway = normalize(normalize(light) + vec3(0., 0., 1.));
  float c = dot(along, halfway.xy);
  float gleam = exp(-c * c * 90.);
  float reach = exp(-dot(light.xy, light.xy) / 150000.);

  // Plocha se vlní, vlákna se v záhybech zhušťují a stmívají.
  float fold = .5 + .5 * sin(s.y * 6.5 + s.x * 1.4 + t * .11 + seed);
  float body = .1 + .9 * fold * fold;

  return line * (.3 + .7 * k) * (body * (.3 + 1.1 * run) + gleam * reach * uPointer.z * 1.25);
}

/* ---------- Stěna, okno a vlákna v místě p ---------- */

// Čtyři tabulky okna, stejné jako v záložní CSS verzi (souřadnice 1440 × 900).
float window_(vec2 p) {
  float k = max(uHero.x / 1440., uHero.y / 900.);
  vec2 v = (p - uSun - uHero * .5) / k + vec2(720., 450.);
  v.x -= 120. + (v.y + 120.) * .36;
  float left = smoothstep(415., 445., v.x) * fade(677., 707., v.x);
  float right = smoothstep(701., 731., v.x) * fade(963., 993., v.x);
  float rows = fade(304., 334., v.y) + smoothstep(324., 354., v.y) * fade(560., 900., v.y);
  return (left + right) * rows * (1. - .75 * clamp(v.y / 820., 0., 1.));
}

vec3 scene(vec2 p, float soften) {
  float inHero = 1. - smoothstep(uHero.y - 260., uHero.y + 40., p.y);

  // Stěna
  float fall = length((p - uHero * vec2(.6, .34)) / (uHero * vec2(.66, .78)));
  float wall = mix(.245, .078, smoothstep(0., 1.05, fall));
  float ceiling = 1. - .62 * (1. - smoothstep(0., 190., p.y));
  // Za navigací je světlo slabší, aby se odkazy dobře četly.
  float sun = window_(p) * inHero * uIntro * uSunLevel * mix(.55, 1., smoothstep(40., 140., p.y));
  float base = mix(.068, wall * ceiling, inHero);

  // Pomalé přelévání tónů přes celou stránku
  float drift = sin(p.x * .0013 + uTime * .05) * sin(p.y * .0017 - uTime * .037 + 1.3);
  base += .012 * drift;

  // Vlákna: tři vrstvy v různé hloubce, každá se za rolováním i kurzorem opozdí jinak
  vec2 m = disturb(p);
  vec2 depth = (uPointer.xy - vec2(uHero.x * .5, uScroll + 450.)) * uPointer.z;
  vec3 light = vec3(TILT * (uPointer.xy - p), 250.);
  vec2 back = vec2(0., uScroll);
  float f = .5 * strands(TILT * (m - back * .74 + depth * .012) / 1000., light, 168., 1.3, soften)
          + .75 * strands(TILT * (m - back * .62 + depth * .028) / 1000., light, 104., 4.1, soften * .8)
          + 1. * strands(TILT * (m - back * .48 + depth * .05) / 1000., light, 52., 7.7, soften * .6);

  // V obsahu jsou vlákna tišší, u nadpisu také: text má přednost.
  // Na úzké obrazovce je nadpis nahoře, na široké vlevo.
  float clear = uHero.x > 1000. ? smoothstep(.24, .58, p.x / uHero.x) : .75 * smoothstep(.3, .44, p.y / uHero.y);
  float quiet = mix(.5, mix(.42, 1., clear), inHero);
  f *= quiet * (.25 + .75 * uIntro) * mix(.3, 1., smoothstep(30., 130., p.y)) * (1. + .55 * sun);

  vec2 a = p - uPointer.xy;
  float pool = exp(-dot(a, a) / 110000.) * uPointer.z;

  float tone = .5 + .5 * sin(uTime * .06 + p.x * .0011 - p.y * .0008);
  vec3 tint = mix(vec3(.84, .91, 1.), vec3(1., .985, .965), tone);
  vec3 c = base * vec3(.992, .996, 1.);
  c += sun * .235 * vec3(1., .982, .95);
  c += pool * .03 * SILVER;
  c += f * .33 * tint;
  return c;
}

/* ---------- Kouřové sklo ---------- */

void main() {
  vec2 p = vec2(gl_FragCoord.x, uSize.y - gl_FragCoord.y) / uScale;
  p.y += uTop;

  int hit = -1;
  float d = 0., shadow = 0., caustic = 0.;
  for (int i = 0; i < uCount; i++) {
    vec2 q = p - uRect[i].xy;
    float di = box(q, uRect[i].zw, uGlass[i].x);
    if (di < 0.) { hit = i; d = di; }
    else if (di < 130.) {
      float away = box(q - vec2(12., 26.), uRect[i].zw - 8., uGlass[i].x + 8.);
      shadow = max(shadow, (1. - smoothstep(-20., 62., away)) * .55 * uGlass[i].w);
      // Světlo, které sklem prošlo, se soustředí pod spodní hranou.
      float below = q.y - uRect[i].w;
      float span = fade(uRect[i].z * .2, uRect[i].z * 1.02, abs(q.x - uRect[i].z * .25));
      caustic += exp(-pow((below - 9.) / 5., 2.)) * span * .05 * uGlass[i].w;
    }
  }

  vec3 c;
  if (hit < 0) {
    c = scene(p, 0.) * (1. - shadow) + caustic * SILVER;
  } else {
    vec4 rect = uRect[hit], g = uGlass[hit];
    float bevel = g.y, lively = g.z, here = g.w;
    vec2 q = p - rect.xy;
    vec2 w = abs(q) - rect.zw + g.x;
    vec2 n = sign(q) * (w.x > 0. && w.y > 0. ? normalize(w) : (w.x > w.y ? vec2(1., 0.) : vec2(0., 1.)));
    float edge = clamp(1. + d / bevel, 0., 1.);     // 1 na okraji, 0 za broušenou hranou
    float curve = edge * edge;

    // Lom: hrana stáčí obraz dovnitř, tělo skla ho mírně zvětší a nerovností litého skla zvlní.
    vec2 bent = rect.xy + q * .92;
    bent += vec2(sin(q.y * .034 + q.x * .008), sin(q.x * .014 + q.y * .01 + 1.)) * (7. + 6. * lively);
    bent -= n * curve * bevel * (2.9 + 1.3 * lively);
    bent = mix(p, bent, here);

    float soften = uFrost[hit] * (1. - edge) * here;
    if (edge > .01) {
      vec2 split = n * curve * (4. + 3. * lively) * here;
      c = vec3(scene(bent + split, soften).r, scene(bent, soften).g, scene(bent - split, soften).b);
    } else {
      c = scene(bent, soften);
    }

    // Kouř: tlumí světlo, ale i v černé je vidět, že tu sklo je.
    vec3 smoke = c * mix(.66, 1.05, curve) + vec3(.026, .027, .03) * (1. + .5 * lively);
    // Světlo rozptýlené v tělese skla: za oblečením je o poznání světlejší místo.
    vec2 v = q / rect.zw - vec2(-.2, -.25);
    smoke += .07 * exp(-dot(v, v) * 1.3) * (1. - .6 * step(6., rect.z / rect.w));
    c = mix(c, smoke, here);

    // Odlesky: okno vlevo nahoře, kurzor a protilehlá vnitřní hrana
    const vec2 L = vec2(-.55, -.835);
    float facing = dot(n, L);
    vec2 a = uPointer.xy - p;
    float close = exp(-dot(a, a) / 60000.) * uPointer.z;
    float rim = exp(-pow((d + .9) / .75, 2.));
    float inner = exp(-pow((d + bevel) / 2.4, 2.));
    float spec = rim * (.13 + .5 * pow(max(facing, 0.), 2.) * (.55 + .45 * fade(-rect.z, rect.z, q.x)) + .7 * close);
    spec += inner * (.055 * max(-facing, 0.) + .15 * close);
    spec += curve * (.07 * facing + .2 * close * (.4 + .6 * max(dot(n, normalize(a + .01)), 0.)));

    // Odraz ateliérového světla: jedna hrana ostrá, druhá se rozplývá. Posouvá se proti kurzoru.
    float across = (q.x + q.y * .55) / rect.z;
    float at = -.35 + .22 * sin(uTime * .09 + float(hit) * 2.1) + .28 * clamp((uPointer.x - rect.x) / rect.z, -1.4, 1.4) * uPointer.z;
    float sheet = across - at;
    spec += smoothstep(-.006, .006, sheet) * fade(0., .55, sheet) * (.034 + .03 * lively);

    c += spec * here * SILVER;
    c = c / (1. + .35 * c * here);
  }

  // Zrno brání pruhům v tmavých přechodech.
  float grain = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - .5;
  color = vec4(c + grain * .011, 1.);
}`
