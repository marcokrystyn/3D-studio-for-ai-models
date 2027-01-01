# Engine

Vykreslí fotorealistické tričko přímo v prohlížeči. Přijímá požadavek podle `contract/mockup-request.schema.json` a vrací výsledek podle `contract/mockup-result.schema.json`.

Vlastník: marcokrystyn

## Vyzkoušet

```
node engine/bridge/server.mjs
```

Otevři http://localhost:4173. Je potřeba Node 22 nebo novější. Tlačítko „Navrhnout s Claudem“ potřebuje nainstalovaný Claude Code, ve kterém jsi přihlášený.

## Použití v UI

```js
import { createEngine } from '../engine/web/studio-engine.js'

const engine = await createEngine()
const result = await engine.render(request, {
  scene: { type: 'ghost', cut: 'oversized', fabric: 'heavy', light: 'studio' },
  onStatus: result => {},      // running podle kontraktu
  onProgress: part => {},      // 0 až 1
  onReport: checks => {},      // kontrola kvality: [{ name, ok, text }]
})

// Víc úhlů se stejným světlem, barvou i expozicí
const shots = await engine.renderSet(request, { scene, angles: ['front', 'back'], onShot: shot => {} })
// [{ angle, name: 'mockup-front.png', result, report }]
```

`request` a `result` odpovídají kontraktu 0.1. `imageUrl` a `modelUrl` jsou adresy `blob:`, po použití je uvolni přes `URL.revokeObjectURL`. `render` nikdy nevyhazuje chybu, vrátí `failed`. Bez `angles` udělá `renderSet` celou sadu dokola.

### Design system

`scene` v kontraktu není a každé pole je nepovinné. Všechny volby s českými názvy jsou v `web/catalog.js`, UI z nich může rovnou postavit nabídky.

| Pole | Hodnoty, první je výchozí |
| --- | --- |
| `type` | `ghost` neviditelná figurína, `flat-lay` položené tričko (jen předek a záda) |
| `cut` | `regular`, `oversized`, `slim`, `cropped`, `vneck` |
| `fabric` | `jersey`, `heavy`, `heather` melír, `washed` předpraná |
| `technique` | `screen` sítotisk, `dtg`, `puff`, `vinyl`, `embroidery`. Jedna hodnota, nebo seznam ve stejném pořadí jako `prints` |
| `allOver` | `false`, `true` = první potisk se opakuje po celém tričku, `widthCm` je velikost opakování |
| `light` | `studio`, `soft`, `dramatic`, `raking`, `overhead`, `rim`, `sun` |
| `surface` | `smooth`, `concrete`, `linen`, `wood` |
| `background` | `#rrggbb`, výchozí podle podkladu |
| `framing` | `full`, `detail` zamíří na potisk, `macro` ukáže očka látky |
| `ratio` | `4:5`, `1:1`, `3:4`, `16:9`, `9:16` |
| `quality` | `standard`, `draft`, `high` |

Barva látky se měří: expozice se nastaví tak, aby osvětlená látka odpovídala zadanému kódu při každém světle. `onReport` vrátí odchylku, přepaly, umístění, ostrost a čitelnost potisku.

Engine umí jen tričko s krátkým rukávem. Na mikinu vrátí `invalid_request`.

Centimetry platí pro velikost L, rozměry každého střihu jsou v `SIZES` v `web/catalog.js`. `three-quarter` se dívá zepředu na levou stranu toho, kdo tričko nosí. Obrázek je vždy PNG. Jako `imageUrl` potisku stačí `blob:` adresa nahraného souboru.

### Napojení stávajícího UI

Takhle může vypadat `ui/engine.js` místo napodobeniny:

```js
import { createEngine } from '../engine/web/studio-engine.js'

/** Výsledky jsou skutečné, UI nemá upozorňovat na ukázku. */
export const IS_SAMPLE = false

export class EngineError extends Error {}

let engine

/** Engine bezi primo v prohlizeci, spusti se az s prvnim mockupem. */
export const createMockup = async (request, { onUpdate, signal } = {}) => {
  engine ??= createEngine().catch(() => {
    engine = undefined
    throw new EngineError("The rendering engine couldn't start. Try reloading the page.")
  })
  const result = await (await engine).render(request, { onStatus: onUpdate })
  signal?.throwIfAborted()
  onUpdate?.(result)
  return result
}
```

## Claude účet

`POST /api/design` na místním serveru spustí `claude -p` ve složce studia, takže se načtou skilly z `.claude/skills/`. Běží pod účtem, ke kterému je člověk na svém počítači přihlášený. Claude smí jen načíst skilly: nečte soubory, nespouští příkazy a nechodí na internet.

Tělo: `{ wish, images: [{ id, name, widthPx, heightPx, colors }], current, chosen, changing, answers, decide }`. Obrázky zůstávají v prohlížeči.

- `chosen`: pole, která zákazník nastavil sám. `changing`: upravuje hotový návrh.
- Když chybí barva, látka nebo místo potisku, odpověď je `{ questions, note }` s nejvýš třemi otázkami. Odpovědi pošli znovu v `answers: [{ question, answer }]`, nebo pošli `decide: true`. Podruhé se Claude neptá.
- Jinak `{ request, scene, angles, brief, changes, promptPack, renderTshirt, note }`. `imageUrl` potisku je `id` obrázku. `changes` popisuje, co studio zmenšilo nebo posunulo, aby potisk nelezl do švů.
- `promptPack` jsou hotové prompty pro jiný generátor, když zákazník chce mikinu, člověka nebo scénu. `renderTshirt` je pak `false`.

`GET /api/skills` vrátí jména a popisy skillů studia.

Server poslouchá jen na `127.0.0.1`. Na veřejném webu takhle fungovat nesmí: přihlášení předplatným Claude nejde nabízet návštěvníkům. Veřejná verze bude potřebovat API klíč na serveru.

Model se dá změnit proměnnou `STUDIO_MODEL`.

## Jak to funguje

| Soubor | Co dělá |
| --- | --- |
| `src/pattern.rs` | pět střihů: díly, švy, límec, lemy v centimetrech |
| `src/cloth.rs` | fyzika látky na neviditelné figuríně a na stole |
| `src/garment.rs` | vyhlazení, žebrování, tloušťka okrajů |
| `src/fabric.rs` | látky, švy, techniky potisku, podklady |
| `src/bvh.rs`, `src/render.rs` | sledování paprsků ve fotostudiu, odstranění šumu |
| `src/baked.rs`, `web/garments/` | ustálené tvary, stahují se až při použití (asi 200 kB každý) |
| `web/catalog.js`, `web/quality.js` | design system a kontrola kvality |
| `src/web.rs`, `web/` | rozhraní pro prohlížeč, výpočet na více jádrech |
| `bridge/` | místní server a Claude |

Bez cizích knihoven.

## Sestavení

Potřebuješ Rust s cílem `wasm32-unknown-unknown`. Ve složce `engine`:

```
cargo test --release
cargo run --release --bin bake
cargo build --release --lib --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/studio_engine.wasm web/
node --test bridge/bridge.test.mjs
```

`bake` je potřeba jen po změně střihu nebo fyziky. Jen část: `bake oversized` nebo `bake flat`.
