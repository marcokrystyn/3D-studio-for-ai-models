---
name: tshirt-realism
description: Jak ladit engine, aby tričko vypadalo jako fotka - látka, záhyby, švy, světlo, šum. Použij při každé změně kódu v engine/src nebo když vykreslené tričko vypadá uměle.
---

# Realistické tričko

Pracuj podle obrázků, ne podle dojmu z kódu. Po každé změně vykresli a podívej se.

## Postup

1. Vykresli stejné tři záběry před změnou i po ní: bílé zepředu, sytá barva ze tří čtvrtin, černé s potiskem. Bílá ukáže stíny a přepaly, černá vlas a hrany, barva tón.
   `cargo run --release --bin render -- vystup.ppm w=620 h=775 spp=12 color=f2f0ea file=oversized-flat-front ground=1`
   Všechny klíče jsou na začátku `src/bin/render.rs`.
2. Najdi jednu největší vadu podle tabulky. Změň jednu věc.
3. Přibliž hrany: podpaží, límec, manžety, boční obrys. Chyby jsou tam.
4. Po změně střihu nebo fyziky spusť `cargo run --release --bin bake`. Jinak engine použije staré tvary. Část jde vybrat jménem: `bake flat`, `bake oversized`.
5. `cargo test --release`, pak sestav WebAssembly podle `engine/README.md`.

## Co prozradí umělý obrázek

| Vada | Příčina | Kde |
| --- | --- | --- |
| Hladké jako plast | málo záhybů, chybí drobná nerovnost | `cloth.rs`: pohyb paží a trupu, `gust`; `fabric.rs`: `height` |
| Souměrné záhyby | simulace bez náhody | `cloth.rs`: `gust`, `sway` |
| Gumová, těžká látka | malá ohebnost nebo velký útlum | `cloth.rs`: `soft` u ohybu, `damp` |
| Švy jako nakreslené | tmavá čára místo prohlubně a zvlnění | `fabric.rs`: `groove` v `look` ubrat, v `height` přidat |
| Papírové okraje | chybí tloušťka | `garment.rs`: `edge_thickness` |
| Zubaté podpaží | vrstvy látky se protínají | `cloth.rs`: `GAP`, `close_pairs` |
| Barva nesedí s kódem | expozice se počítá z málo osvětlené látky | `exposure` v `web/quality.js` |
| Ležící tričko jako vyžehlené | málo záhybů při položení | `cloth.rs`: `creases` |
| Vystouplý potisk bez objemu | nízká výška nebo široký okraj | `fabric.rs`: `Ink::look` |
| Plochý tvar | doplňkové světlo je moc silné | `render.rs`: poměr hlavního a doplňkového světla |
| Nálepka místo potisku | potisk nemá strukturu látky | `fabric.rs`: `look`, lesk a tón pod potiskem |
| Zvlněný potisk | souřadnice se nehladí s tvarem | `garment.rs`: `subdivide` |
| Fleky | málo vzorků | počet vzorků v `web/request.js` |

## Pravidla látky

- Bavlna je matná. Jediný lesk je jemný vlas na hranách proti světlu.
- Odrazivost látky je mezi 0,012 a 0,84. Nikdy nula, nikdy jedna.
- Záhyby vycházejí z míst, kde je látka držená: ramena, podpaží, hrudník. Dolů se rozšiřují.
- Bílé tričko trochu prosvítá, potisk ne.
- Detail menší než pixel se musí vynechat, jinak bliká. Hlídá to `fp` v `height`.

## Měření

Porovnávej s vlastním předchozím snímkem při stejném rozměru, počtu vzorků i náhodném čísle. Zrychlení, které změní obraz, není zrychlení.
