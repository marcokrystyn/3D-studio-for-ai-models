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
  scene: { light: 'studio', background: '#e6e6e6', framing: 'full', quality: 'standard' },
  onStatus: result => {},      // running podle kontraktu
  onProgress: part => {},      // 0 až 1
})
```

`request` a `result` odpovídají kontraktu 0.1. `imageUrl` a `modelUrl` jsou adresy `blob:`, po použití je uvolni přes `URL.revokeObjectURL`. `render` nikdy nevyhazuje chybu, vrátí `failed`.

`scene` v kontraktu není a je nepovinná:

| Pole | Hodnoty |
| --- | --- |
| `light` | `studio`, `soft`, `dramatic` |
| `background` | `#rrggbb` |
| `framing` | `full`, `detail` |
| `quality` | `draft`, `standard`, `high` |

Engine umí jen tričko. Na mikinu vrátí `invalid_request`.

Centimetry platí pro velikost L: 53 cm na šířku, 71 cm na délku. `three-quarter` se dívá zepředu na levou stranu toho, kdo tričko nosí. Obrázek je vždy PNG. Jako `imageUrl` potisku stačí `blob:` adresa nahraného souboru.

### Napojení stávajícího UI

Takhle může vypadat `ui/engine.js` místo napodobeniny:

```js
import { createEngine } from '../engine/web/studio-engine.js'

export class EngineError extends Error {}

let engine

/** Engine bezi primo v prohlizeci, spusti se az s prvnim mockupem. */
export const createMockup = async (request, { onUpdate, signal } = {}) => {
  engine ??= createEngine().catch(() => {
    engine = undefined
    throw new EngineError('Engine se nepodařilo spustit. Zkus obnovit stránku.')
  })
  const result = await (await engine).render(request, { onStatus: onUpdate })
  signal?.throwIfAborted()
  onUpdate?.(result)
  return result
}
```

## Claude účet

`POST /api/design` na místním serveru spustí `claude -p` ve složce studia, takže se načtou skilly z `.claude/skills/`. Běží pod účtem, ke kterému je člověk na svém počítači přihlášený. Claude smí jen načíst skilly: nečte soubory, nespouští příkazy a nechodí na internet.

Tělo: `{ wish, images: [{ id, name, widthPx, heightPx, colors }], current }`. Odpověď: `{ request, scene, note }`, kde `imageUrl` potisku je `id` obrázku. Obrázky zůstávají v prohlížeči.

Server poslouchá jen na `127.0.0.1`. Na veřejném webu takhle fungovat nesmí: přihlášení předplatným Claude nejde nabízet návštěvníkům. Veřejná verze bude potřebovat API klíč na serveru.

Model se dá změnit proměnnou `STUDIO_MODEL`.

## Jak to funguje

| Soubor | Co dělá |
| --- | --- |
| `src/pattern.rs` | střih trička: díly, švy, límec, lemy v centimetrech |
| `src/cloth.rs` | fyzika látky na neviditelné figuríně |
| `src/garment.rs` | vyhlazení, žebrování, tloušťka okrajů |
| `src/fabric.rs` | vzhled bavlny, švy, potisk |
| `src/bvh.rs`, `src/render.rs` | sledování paprsků ve fotostudiu, odstranění šumu |
| `src/baked.rs` | hotové tričko přibalené do enginu |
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

`bake` je potřeba jen po změně střihu nebo fyziky.
