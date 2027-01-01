---
name: print-placement
description: Velikost, umístění a technika potisku na tričku v centimetrech tak, jak to dělají skutečné tiskárny. Použij vždy, když mockup obsahuje logo, grafiku, text nebo jiný potisk.
---

# Umístění potisku

Na falešném mockupu potisk nejčastěji prozradí špatná velikost nebo místo. Drž se rozměrů, ve kterých se opravdu tiskne.

## Souřadnice

Velikost L. Výška obrázku se dopočítá z poměru stran: `výška = widthCm × heightPx / widthPx`.

| `cut` | šířka × délka | límec vpředu končí | střed předku | střed zad |
| --- | --- | --- | --- | --- |
| `regular` | 53 × 71 | 12 | 37 | 35 |
| `oversized` | 61 × 74 | 12 | 38 | 37 |
| `slim` | 49 × 70 | 12 | 36 | 34 |
| `cropped` | 57 × 56 | 12 | 30 | 28 |
| `vneck` | 53 × 71 | 18 | 40 | 35 |

Všechno v centimetrech, výšky se měří dolů od nejvyššího bodu ramene. Límec vzadu končí 4 až 5 cm pod ramenem.

- `offsetXCm`: kladné číslo posune potisk doprava, jak se na danou stranu díváš.
- `offsetYCm`: kladné číslo posune potisk dolů. Nula je střed z tabulky, na rukávu jeho prostředek.
- `left-sleeve` a `right-sleeve` jsou z pohledu toho, kdo tričko nosí. Levý rukáv je proto na snímku zepředu vpravo.

`offsetYCm = požadovaná horní hrana + výška / 2 − střed`.

## Obvyklé potisky

| Potisk | placement | widthCm | offsetXCm | výška na tričku |
| --- | --- | --- | --- | --- |
| zákazník velikost neřekl | `front` | třetina šířky trička: 18, oversized 20, slim 16 | 0 | horní hrana 7 cm pod límcem |
| velká grafika vpředu | `front` | 28 až 32, oversized až 36 | 0 | horní hrana 6 až 8 cm pod límcem |
| nápis přes hrudník | `front` | 26 až 30 | 0 | střed 23 cm pod ramenem |
| malé logo na srdci | `front` | 8 až 10 | 9 | střed 21 cm pod ramenem, véčko 24 |
| velká grafika na zádech | `back` | 30 až 35 | 0 | horní hrana 12 až 14 cm pod ramenem |
| malý nápis pod límcem vzadu | `back` | 8 až 12 | 0 | střed 10 cm pod ramenem |
| logo na rukávu | `left-sleeve` nebo `right-sleeve` | 6 až 8 | 0 | posun 0 |

Příklad: `regular`, obrázek 1000 × 1250 px v šířce 30 cm je vysoký 37,5 cm. Horní hrana má být 19 cm pod ramenem, `offsetYCm` je 19 + 18,75 − 37 = 0,75.

Řekne-li zákazník rozměr nebo místo sám, použij přesně jeho hodnotu.

**Vzor po celém tričku:** `allOver: true`. Použije se první potisk a `widthCm` je velikost jednoho opakování, obvykle 6 až 15 cm.

## Technika

| `technique` | Jak vypadá | Kdy |
| --- | --- | --- |
| `screen` | krycí barva, lehce vystouplá | výchozí, plné barvy |
| `dtg` | barva vsáklá do látky | fotky, přechody, mnoho barev |
| `puff` | nafouklá pěna se stínem | „3D potisk“, „puff“, tučné nápisy |
| `vinyl` | hladká lesklejší fólie | jména, čísla, sportovní dresy |
| `embroidery` | viditelné nitě | malé logo, prémiový dojem. Jen jednoduché tvary, tahy aspoň 2 mm |

## Meze

- Předek a záda: aspoň 2 cm od límce, 4,5 cm od spodního okraje a 2,5 cm od bočního švu a průramku.
- Rukáv: šířka nejvýš 13 cm, u `slim` 11 cm, výška nejvýš 10 cm.
- Obrázek na výšku omez výškou, ne šířkou. Co mez překročí, studio zmenší nebo posune a zákazníkovi to napíše.
- Ostrost: na tisk je potřeba aspoň 60 px na centimetr. Má-li obrázek méně než 25 px na centimetr, napiš to do `note`.

## Čitelnost

`colors` jsou hlavní barvy obrázku. Když splývají s barvou látky a zákazník barvu trička neurčil, zvol jinou barvu trička. Když ji určil, nech ji a upozorni v `note`.

Jeden výrazný potisk vypadá lépe než tři. Víc potisků na jedné straně dávej, jen když o to zákazník řekl.
