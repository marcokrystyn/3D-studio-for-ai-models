# Fabric & Light Descriptors

Realism depends on three cues: surface texture, drape physics, light
interaction. Use these phrases verbatim in prompts.

## Cotton jersey (tričko, lightweight)
- “medium-weight cotton jersey, visible knit loops, soft matte surface”
- Drape: “fluid drape, small diagonal folds below the chest, hem curls slightly”
- Light: “soft diffuse light, low specular, no plastic sheen”

## Heavyweight cotton (oversized tee)
- “heavyweight 240gsm cotton, dense knit, structured body, slight stiffness at seams”
- Drape: “boxy silhouette, broad shallow folds, shoulders hold their shape”
- Light: “studio softbox, gentle shadow under the armhole”

## French terry / fleece (mikina, hoodie)
- “brushed french terry interior, loop-back exterior, plush surface, visible fuzz”
- Drape: “thick folds at the elbow, hood collapses with weight, kangaroo pocket
  bulges slightly”
- Light: “side light reveals fuzz, soft shadow in the hood cavity”

## Ribbed knit (lemy, manžety)
- “2×2 ribbed knit, vertical ridges, elastic recovery”
- Light: “raking light catches each ridge”

## Light behavior cheat-sheet
- Side/raking light → reveals weave and fuzz
- Frontal flat light → flattens texture (avoid for fabric proof)
- Rim light → separates garment from background
- Never over-smooth: denoising erases weave; over-sharpening creates false edges

## Heather (melír)
- “heather cotton jersey, fine two-tone fiber flecks running along the knit”
- Light: “soft side light keeps the flecks readable”

## Garment-washed cotton (předpraná)
- “garment-dyed washed cotton, faded seams and hem edges, soft vintage tone”
- Drape: “relaxed, slightly puckered seams”

## Print techniques
- Screen print: “opaque plastisol ink, slightly raised, knit faintly visible through”
- DTG: “ink absorbed into the fibers, no raised edge, knit fully visible”
- Puff: “raised foam ink, rounded edges, matte, casts a tiny shadow”
- Vinyl: “smooth heat-transfer film, clean cut edge, soft satin reflection”
- Embroidery: “dense satin stitch, visible thread direction, raised edge, slight sheen”

## Studio engine values

| Descriptor | `scene` value |
| --- | --- |
| Cotton jersey | `fabric: jersey` |
| Heavyweight cotton | `fabric: heavy`, usually with `cut: oversized` |
| Heather | `fabric: heather` |
| Garment-washed | `fabric: washed` |
| Side/raking light | `light: raking` |
| Rim light | `light: rim` |
| Soft diffuse light | `light: soft` |
| Overhead catalog light | `light: overhead` |
| Hard sunlight | `light: sun` |
| French terry, fleece, 2×2 rib hoodie parts | not in the engine, prompt pack only |
