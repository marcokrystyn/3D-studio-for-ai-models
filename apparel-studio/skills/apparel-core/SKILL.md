---
name: apparel-core
description: Turns a picture, a garment pattern or OpenSCAD code into a closed, validated model for 3D printing with the apparel-studio tools. Use it for every request to make, change, check or export a 3D model.
---

# From a request to a printable model

Everything runs on the user's computer. A picture takes minutes, so do not repeat a generation to fix what `refine_3d` can change.

## Pick the way

| Request | Preset |
| --- | --- |
| Object in a picture | `default`, for a quick look `draft` |
| T-shirt in a picture | `tee` |
| T-shirt with a given cut, no picture | `tee-pattern`, set `options.cut` |
| Exact dimensions, holes, text, mechanical part | `scad`, write the code into `options.script` |

Ask only when the answer changes the result and nothing suggests it: the size of the model, or which object in the picture to use. Otherwise choose and say what you chose.

## Steps

1. `generate_3d`. Pass the full path of the picture and the height in `options.height_mm` when the user gave one.
2. Read `issues` in the answer. When an issue has a `fix`, pass it to `refine_3d`. Stop after three rounds and tell the user what is left.
3. `validate_for_print` with the user's printer when they named one: `options.bed_mm`, `options.min_wall_mm`.
4. `export_mesh`: `3mf` for printing in colour and for slicers, `stl` when asked for it, `glb` for the web and previews, `obj` for other editors.
5. Report the path of the file, the size in millimetres and every warning that remains.

Each change makes a new `mesh_id`. The old one still works, so go back to it when a change did not help.

## Be honest about the result

- One picture does not show the back. The model guesses it. Say so when the back matters.
- Text, logos and thin straps come out soft. For sharp text use `scad`.
- Dimensions follow from the height only. The picture carries no scale.
- `printable: true` means closed, thick enough and small enough. It does not mean the shape matches the picture.

More: `apparel-core/references/printing.md`, `apparel-core/references/pictures.md` through `get_schema`.
