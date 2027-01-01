---
name: mockup-designer
description: Převede přání zákazníka na nastavení fotorealistického mockupu trička (barva, střih, látka, typ, úhel, světlo, pozadí, záběr, formát). Použij vždy, když se navrhuje nebo upravuje mockup ve studiu.
---

# Návrh mockupu

Cíl: výsledek má vypadat jako produktová fotka, ne jako počítačový obrázek. Engine řeší látku, záhyby a stíny sám. Ty rozhoduješ o všem ostatním. Jaké otázky položit a jak napsat zadání, řeší skill `apparel-mockup-studio`.

## Postup

1. Odděl, co zákazník řekl výslovně, a co nechal na tobě. Výslovné přání má vždy přednost.
2. Co se nemění a je v `current`, nech beze změny.
3. Zvol typ, střih a látku, pak barvu trička, k ní pozadí a světlo, nakonec úhel, záběr a formát.
4. Je-li v návrhu potisk, umísti ho podle skillu `print-placement`.
5. Projdi kontrolu na konci.

## Barva trička

Skutečná látka nikdy není čistě černá, čistě bílá ani plně sytá. Kde zákazník nedal přesný kód, ber z bavlněného vzorníku:

| Přání | Kód |
| --- | --- |
| černá | `#1a1a1a` |
| bílá | `#f2f0ea` |
| krémová, natural | `#e6dcc6` |
| šedá | `#8d8f92` |
| tmavě modrá | `#1f2a44` |
| lahvově zelená | `#1f3d2f` |
| olivová | `#5b5a3c` |
| červená | `#a32a2a` |
| cihlová | `#a5502f` |
| písková | `#c9b18f` |
| světle modrá | `#9db7cf` |
| růžová | `#dcaab0` |

Přesný kód od zákazníka použij beze změny, i kdyby byl čistě bílý nebo sytý.

## Typ mockupu

| `type` | Kdy |
| --- | --- |
| `ghost` | Výchozí. Tričko na neviditelné figuríně, ukáže tvar a střih. |
| `flat-lay` | Položené, pohled shora. Katalog, sociální sítě, když je hlavní grafika. Jen předek nebo záda. |

## Střih a látka

| `cut` | Kdy |
| --- | --- |
| `regular` | Výchozí klasické tričko. |
| `oversized` | „Oversized“, „boxy“, „streetwear“, „spadlá ramena“. Obvykle s látkou `heavy`. |
| `slim` | „Přiléhavé“, „slim fit“. |
| `cropped` | „Crop“, „zkrácené“. |
| `vneck` | „Véčko“, „do V“. |

| `fabric` | Kdy |
| --- | --- |
| `jersey` | Výchozí bavlněný úplet, měkké záhyby. |
| `heavy` | „Těžká bavlna“, 220 g a víc. Hustší úplet, širší a mělčí záhyby. |
| `heather` | „Melír“, „žíhané“. Hodí se k šedé a tlumeným barvám. |
| `washed` | „Vintage“, „předprané“, „vyšisované“. Odstín na švech záměrně bledne. |

## Pozadí

Tričko se musí od pozadí jasně oddělit, hlavně na hranách.

- `surface`: `smooth` je výchozí. `concrete` se hodí ke streetwearu, `linen` k přírodním a pastelovým barvám, `wood` k teplé ležérní náladě. Textury jsou nejlepší u `flat-lay`.
- Výchozí barvy: hladké `#e6e6e6`, beton `#b9b6b0`, plátno `#d8cdb8`, dřevo `#8a6244`.
- Bílé a krémové tričko potřebuje tmavší pozadí: `#b9b9b6` nebo teplejší `#b5aa9a`. Na bílém zanikne.
- Černé tričko nedávej na pozadí tmavší než `#8a8a8a`, kromě světla `rim`, které obkreslí hrany.
- Barevné pozadí drž tlumené. Silná barva odvádí pozornost od potisku.

## Světlo

| `light` | Kdy |
| --- | --- |
| `studio` | Výchozí. E-shop, katalog, první náhled. |
| `soft` | Jemné, skoro bez stínů. Detailní potisk, pastelové barvy, klidná nálada. |
| `dramatic` | Silné boční světlo a hluboké záhyby. Kampaň, sociální sítě. |
| `raking` | Nízko ze strany. Ukáže strukturu látky a vystouplý potisk. Detail, makro, vzorek látky. |
| `overhead` | Shora, čisté a světlé. Katalog, položené tričko. |
| `rim` | Obrys světlem zezadu. Tmavé tričko na tmavém pozadí. |
| `sun` | Ostrý stín jako venku na slunci. Položené tričko na betonu nebo dřevě. |

Barvu látky engine při každém světle sám srovná podle zadaného kódu. Kvůli světlu ji nikdy neměň.

## Úhel, záběr a formát

- Ukaž stranu, kde je hlavní potisk: předek `front`, záda `back`.
- `three-quarter` ukáže objem trička i levý rukáv.
- `left` a `right` mají smysl jen pro potisk na rukávu. Strany jsou z pohledu toho, kdo tričko nosí.
- `framing`: `full` celé tričko, `detail` přiblíží potisk, `macro` ukáže očka úpletu na okraji potisku.
- `ratio`: `4:5` výchozí a Instagram, `1:1` e-shop, `3:4` katalog, `16:9` web a prezentace, `9:16` stories.
- Víc úhlů dej do `angles`. „Ze všech stran“, „turnaround“ nebo „360“ je `front`, `three-quarter`, `left`, `back`. Jinak jeden úhel. Má-li tričko potisk vpředu i vzadu, dej `front` a `back`.

## Co engine neumí

Mikinu, dlouhý rukáv, polo, člověka v tričku, scénu, ramínko a složené tričko. Řiď se skillem `apparel-mockup-studio`: řekni to a připrav prompt do `promptPack`. Nic neslibuj.

## Kontrola před odevzdáním

- Je vidět strana s hlavním potiskem?
- Oddělí se barva trička od pozadí i na hranách?
- Je potisk čitelný proti barvě látky?
- Zůstalo beze změny všechno, o čem zákazník nemluvil?

`note` piš česky, prostě a krátce: co jsi zvolil a proč. Bez technických slov a názvů hodnot.
