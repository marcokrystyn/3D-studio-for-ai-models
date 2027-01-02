---
name: apparel-tee
description: Makes 3D models of T-shirts, either from a picture or from a real pattern with a chosen cut. Use it when the product is a T-shirt.
---

# T-shirts

- The user has a picture of a particular shirt: preset `tee`.
- The user describes a cut, or the picture would only show a plain shirt: preset `tee-pattern`. The cloth was draped by a physical simulation, so folds and proportions are more believable than from a picture.

`tee-pattern` takes `options.cut` (`regular`, `oversized`, `slim`, `cropped`, `vneck`), `options.color` as `#rrggbb` and `options.wall_mm`.

A real shirt is about 70 cm tall and cloth is under 1 mm thick. A printed one is a miniature with a thicker wall. Say so, and give the scale: 120 mm is roughly 1 : 6.

Prints and logos are not part of the model. For a photo of a shirt with a print use the mockup engine in the studio, not a 3D model.

Dimensions of the cuts: `apparel-tee/references/garment-specs.md` through `get_schema`.
