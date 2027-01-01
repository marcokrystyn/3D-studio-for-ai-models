---
name: print-placement
description: Velikost a umístění potisku na tričku v centimetrech tak, jak to dělají skutečné tiskárny. Použij vždy, když mockup obsahuje logo, grafiku, text nebo jiný potisk.
---

# Umístění potisku

Na falešném mockupu potisk nejčastěji prozradí špatná velikost nebo místo. Drž se rozměrů, ve kterých se opravdu tiskne.

## Souřadnice

Tričko je velikost L: 53 cm široké, 71 cm dlouhé. Výška obrázku se dopočítá z poměru stran: `výška = widthCm × heightPx / widthPx`.

- `offsetXCm`: kladné číslo posune potisk doprava, jak se na danou stranu díváš.
- `offsetYCm`: kladné číslo posune potisk dolů.
- Nulový posun je střed místa: na předku 37 cm pod ramenem, na zádech 35 cm pod ramenem, na rukávu uprostřed.
- `left-sleeve` a `right-sleeve` jsou z pohledu toho, kdo tričko nosí. Levý rukáv je proto na snímku zepředu vpravo.

Horní hrana potisku je `střed + offsetYCm − výška / 2` centimetrů pod ramenem. Výstřih vpředu končí 12 cm pod ramenem a vzadu 4 cm.

## Obvyklé potisky

| Potisk | placement | widthCm | offsetXCm | offsetYCm |
| --- | --- | --- | --- | --- |
| velká grafika vpředu | `front` | 28 až 32 | 0 | horní hrana 18 až 20 cm pod ramenem |
| nápis přes hrudník | `front` | 26 až 30 | 0 | střed 23 cm pod ramenem, tedy −14 |
| malé logo na srdci | `front` | 8 až 10 | 9 | −16 |
| velká grafika na zádech | `back` | 30 až 35 | 0 | horní hrana 12 až 14 cm pod ramenem |
| malý nápis pod límcem vzadu | `back` | 8 až 12 | 0 | −25 |
| logo na rukávu | `left-sleeve` nebo `right-sleeve` | 6 až 8 | 0 | 0 |

Posun velké grafiky vždy spočítej z její výšky. Příklad: obrázek 1000 × 1250 px v šířce 30 cm je vysoký 37,5 cm. Horní hrana má být 19 cm pod ramenem, střed je tedy na 37,75 cm a `offsetYCm` je 0,75.

## Meze

- Předek a záda: nejvýš 36 cm na šířku a 46 cm na výšku. Obrázek na výšku proto omez výškou, ne šířkou.
- Rukáv: nejvýš 9 cm na šířku a 10 cm na výšku.
- Potisk nesmí zasahovat do límce, lemu ani švů. Nech aspoň 3 cm.
- Ostrost: na tisk je potřeba aspoň 60 px na centimetr. Má-li obrázek méně než 25 px na centimetr, zmenši ho nebo to napiš do `note`.

## Čitelnost

`colors` jsou hlavní barvy obrázku. Když splývají s barvou látky a zákazník barvu trička neurčil, zvol jinou barvu trička. Když ji určil, nech ji a upozorni v `note`.

Jeden výrazný potisk vypadá lépe než tři. Víc potisků na jedné straně dávej, jen když o to zákazník řekl.
