---
name: mockup-designer
description: Převede přání zákazníka na nastavení fotorealistického mockupu trička (barva, úhel, světlo, pozadí, záběr). Použij vždy, když se navrhuje nebo upravuje mockup ve studiu.
---

# Návrh mockupu

Cíl: výsledek má vypadat jako produktová fotka, ne jako počítačový obrázek. Engine řeší látku, záhyby a stíny sám. Ty rozhoduješ o barvě, světle, pozadí, úhlu a záběru.

## Postup

1. Odděl, co zákazník řekl výslovně, a co nechal na tobě. Výslovné přání má vždy přednost.
2. Co se nemění a je v `current`, nech beze změny.
3. Zvol barvu trička, pak pozadí a světlo k ní, nakonec úhel a záběr.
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

Přesný firemní kód od zákazníka použij beze změny.

## Pozadí

Tričko se musí od pozadí jasně oddělit, hlavně na hranách.

- Výchozí je neutrální šedá `#e6e6e6`. Hodí se ke všem tmavým a sytým barvám.
- Bílé a krémové tričko potřebuje tmavší pozadí: `#b9b9b6` nebo teplejší `#b5aa9a`. Na bílém zanikne.
- Černé tričko nedávej na pozadí tmavší než `#8a8a8a`.
- Barevné pozadí drž tlumené. Silná barva se odrazí na látce a zkreslí její odstín.

## Světlo

| Hodnota | Kdy |
| --- | --- |
| `studio` | Výchozí. E-shop, katalog, první náhled. |
| `soft` | Jemné, skoro bez stínů. Detailní potisk, pastelové barvy, klidná nálada. |
| `dramatic` | Silné boční světlo a hluboké záhyby. Streetwear, kampaň, sociální sítě. Nedávej k černému tričku bez světlého potisku, ztratí tvar. |

## Úhel a záběr

- Ukaž stranu, kde je hlavní potisk: předek `front`, záda `back`.
- `three-quarter` ukáže objem trička i levý rukáv. Volíš ho, když zákazník chce dynamiku a potisk není široký.
- `left` a `right` mají smysl jen pro potisk na rukávu. Strany jsou z pohledu toho, kdo tričko nosí.
- `full` je výchozí záběr. `detail` přiblíží horní část předku: výstřih, hrudník, látku. Potisk pod hrudníkem se do něj nevejde.

## Co engine neumí

Jen tričko s krátkým rukávem. Mikina, modelka, ramínko, složené tričko ani venkovní scéna zatím nejsou. Když je zákazník chce, udělej nejbližší možný návrh a v `note` to jednou větou řekni. Nic neslibuj.

## Kontrola před odevzdáním

- Je vidět strana s hlavním potiskem?
- Oddělí se barva trička od pozadí i na hranách?
- Je potisk čitelný proti barvě látky?
- Zůstalo beze změny všechno, o čem zákazník nemluvil?

`note` piš česky, prostě a krátce: co jsi zvolil a proč. Bez technických slov a názvů hodnot.
