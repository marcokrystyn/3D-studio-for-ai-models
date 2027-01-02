# UI

Uživatelské rozhraní studia: výběr oblečení a barvy, nahrání potisku, jeho umístění v centimetrech, úhel pohledu a vytvoření mockupu. K tomu landing page, která studio představuje.

Rozhraní je anglicky. Vzhled je Liquid Glass (tmavé sklo a studiové pozadí s reflektorem, na kterém leží oblečení). Design brief, paleta, písmo a pravidla pohybu jsou v [DESIGN.md](DESIGN.md).

Vlastník: pavelkubinec007-cpu

## Technologie

Čisté HTML, CSS a JavaScript (ES moduly). Nic se neinstaluje a nesestavuje.

| Soubor | Co dělá |
|---|---|
| `index.html` | obrazovka studia |
| `styles.css` | vzhled studia |
| `app.js` | formulář, schéma rozvržení, souhrn, stavy a export rozvržení do PNG |
| `glass.css` | společné tokeny (barvy, mezery, zaoblení, pohyb), sklo, studiové pozadí a tlačítka |
| `glass.js` | společný pohyb: odlesk za kurzorem, zvlnění po stisku, indikátory přepínačů, odhalení při posunu, paralaxa |
| `garments.js` | kresba trička a mikiny v cm (střih, švy, žebrování, světlo a záhyby) a umístění potisku, pro studio i landing page |
| `landing/` | landing page (`index.html`, `style.css`, `script.js`), její živá ukázka (`workspace.css`, `workspace.js`) a optické pozadí se sklem (`optics.js`, `optics.glsl.js`) |
| `request.js` | sestaví požadavek a zkontroluje ho podle `contract/mockup-request.schema.json` |
| `engine.js` | **jediné místo, kde UI mluví s enginem** |

## Spuštění

UI čte ukázky z `contract/examples/`, proto se spouští přes lokální server z kořene repozitáře:

```
py -m http.server 8790 --bind 127.0.0.1
```

Pak otevři studio na <http://127.0.0.1:8790/ui/> a landing page na <http://127.0.0.1:8790/ui/landing/>.

Písmo Geist se načítá z Google Fonts. Bez internetu se použije systémové písmo.

## Engine

Dokud engine není, `engine.js` ho napodobuje: vrací data z `contract/examples/` a projde stavy `queued`, `running` a `succeeded`.
Stav `failed` se ukáže s `?demo=error` v adrese: <http://127.0.0.1:8790/ui/?demo=error>.

Dokud je v `engine.js` `IS_SAMPLE = true`, studio u výsledku upozorňuje, že jde o ukázku. Se skutečným enginem ji přepni na `false`.

Až bude engine hotový, vymění se jen `engine.js`. Funkce `createMockup(request, { onUpdate, signal })` dostane požadavek podle kontraktu, průběžné stavy posílá do `onUpdate` a vrátí konečný výsledek podle `contract/mockup-result.schema.json`.

## Co zatím chybí v kontraktu

- Jak předat enginu nahraný obrázek potisku. UI teď do `imageUrl` dává lokální adresu `blob:`, kterou engine nepřečte.
- Meze šířky a posunu potisku pro jednotlivá místa. UI zatím používá vlastní meze v `app.js` (`LIMITS`).
