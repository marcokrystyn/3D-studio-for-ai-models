# MCP tools

The server speaks MCP over standard input and output: `apparel-studio mcp`.

| Tool | Parameters | Answer |
| --- | --- | --- |
| `generate_3d` | `preset`, `image_path?`, `options?` | `mesh_id`, size, triangles, `printable`, `issues`, `notes` |
| `refine_3d` | `mesh_id`, `instruction` | the same with a new `mesh_id` |
| `validate_for_print` | `mesh_id`, `options?` | full report |
| `export_mesh` | `mesh_id`, `format`, `options?` | `file_path` |
| `get_schema` | `tool_name` | schema of a tool, guide of a skill, or a file of a skill |

`tools/list` has only names, one sentence and bare parameters. Every detail comes from `get_schema`, so this page does not repeat it:

```
get_schema("generate_3d")
get_schema("apparel-core")
get_schema("apparel-core/references/printing.md")
```

## Instructions of `refine_3d`

Commands separated by `;`, done in order:

| Command | Meaning |
| --- | --- |
| `height 120` | scale the whole model to this height in mm |
| `scale 1.5`, `stretch 1 1 0.8` | |
| `rotate x 90`, `mirror x` | |
| `smooth 3` | rounds of smoothing that keep the size |
| `simplify 20000` | number of triangles |
| `flat base 1` | press the lowest millimetre flat |
| `thicken 0.5` | grow a solid outwards, give a wall to an open surface |
| `remesh 200` | rebuild as one solid, 200 cells along the longest side |
| `keep largest` | throw away every other part |
| `stand` | turn a tilted model onto its widest base, done after every picture |
| `color #1f3d2f` | |
| `repair` | |

The tool does not understand free text on purpose. The AI model translates, the engine does exactly what it was told. A change that breaks a closed model is repaired and mentioned in `notes`.

Editing one place ("make the left handle thicker") is not possible yet.

## Errors

A failed call has `isError` and a sentence that says what to do, for example which options exist.

## Connecting

```
apparel-studio register claude-code
apparel-studio register claude-desktop
```

The first runs `claude mcp add --scope user apparel-studio -- <path> mcp`. Claude Code rewrites its settings while running, so editing `~/.claude.json` from outside could lose data. The second edits `claude_desktop_config.json`, keeps everything else and leaves the old file as `.bak`.

ChatGPT has no settings file to edit. The command prints what to enter by hand, if the installed version supports local servers. This was not tested.
