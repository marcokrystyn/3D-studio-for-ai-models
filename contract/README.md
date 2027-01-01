# Kontrakt mezi UI a enginem

Verze **0.1**, návrh k připomínkám.

- [`mockup-request.schema.json`](mockup-request.schema.json): co UI posílá
- [`mockup-result.schema.json`](mockup-result.schema.json): co engine vrací
- [`examples/`](examples/): ukázková data pro vývoj UI bez enginu

## Průběh

1. UI pošle požadavek s vlastním `requestId`.
2. Engine vrací výsledek se stejným `requestId` a stavem `queued`, `running`, `succeeded` nebo `failed`.
3. Při `succeeded` je vyplněné `imageUrl` a `modelUrl` podle toho, co UI chtělo v `outputs`. Nevyžádaný výstup je `null`.
4. Při `failed` je vyplněné `error`. Text v `error.message` je určený pro uživatele.

Rozměry potisku jsou v centimetrech. `offsetXCm` je posun doprava a `offsetYCm` posun dolů od středu zvoleného místa, z pohledu na oblečení zepředu na danou stranu.

Cesty v ukázkách jsou relativní k souboru ukázky.

## Zatím nerozhodnuto

- Jak se data přenášejí (HTTP API, soubory nebo jinak).
- Jak se nahrává obrázek potisku a kde se ukládají výsledky.
- Které další typy oblečení přidat.
