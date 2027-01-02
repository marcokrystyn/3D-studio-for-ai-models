# Skill pack format 1

A folder or a zip with one folder inside. The name of the folder is the id.

```
apparel-tee/
  manifest.json
  SKILL.md              guide for the AI model, with name and description at the top
  references/*.md       details the guide points to
  scripts/*.py          optional checks for authors
```

Start from `skills/_template`.

## manifest.json

| Field | Meaning |
| --- | --- |
| `format` | `1` |
| `id` | a-z, 0-9 and `-`, same as the folder |
| `version` | `1.2.3` |
| `description` | one sentence |
| `compatible_models` | ids from `models/manifest.json`, empty for all. Information for the user, it does not block anything |
| `tier` | `free` or a tier of the licence. Information for the interface, it does not block anything |
| `presets` | see below, names must be unique among all packs |
| `scripts` | names of files in `scripts/` |

Unknown fields are an error, so a typo does not pass.

## Preset

| Field | Default | Meaning |
| --- | --- | --- |
| `description` | required | the AI model chooses by it |
| `source` | `image` | `image`, `garment` (pattern) or `scad` |
| `height_mm` | | |
| `triangles` | 60000 | |
| `smooth` | 2 | |
| `cut`, `wall_mm` | `regular`, 1.6 | only for `garment` |
| `limits` | 1.2 mm, 45°, 220 x 220 x 250 mm | `min_wall_mm`, `overhang_deg`, `bed_mm` |
| `max_parts` | | check after each generation |
| `width_to_height` | | `[lowest, highest]`, check after each generation |

The checks run in the engine after every generation and every change. They replace Python scripts there, because running code from a downloaded pack without asking would give it the whole computer, and users would need Python.

## Scripts

`apparel-studio skills validate ./my-pack --run-scripts` runs them with the path of the pack as the only argument. A non-zero exit code is a failure.

## Trying a pack

```
apparel-studio skills validate ./my-pack
APPAREL_STUDIO_SKILLS=./ apparel-studio skills list
apparel-studio skills install my-pack.zip
```

Packs are read again on each use, so a saved change works at once. A pack in the user's folder replaces a built-in one with the same id. A broken pack is skipped and its error is shown by `skills list`.
