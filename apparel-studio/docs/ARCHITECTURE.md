# Architecture

Everything runs on the user's computer. The application never calls an AI service. The user's own AI application starts it and calls its tools.

```
Claude Code, Claude Desktop          interface (Pavel)
          | MCP over stdio                 | Tauri commands
   crates/mcp-server              apps/desktop/src-tauri        crates/cli
          \_____________________________|_____________________________/
                                 crates/studio
        ______________________________|______________________________
       |              |               |              |               |
  crates/i2d     crates/codegen   crates/engine  crates/skills  crates/license
  picture ->     pattern or       repair, check, packs and      offline JWT
  raw mesh       OpenSCAD ->      export         presets
```

| Crate | What it does |
| --- | --- |
| `engine` | Mesh, half-edge topology, hole filling, normals, self-intersections, voxel rebuild, simplification (quadrics), print validation, STL, 3MF, GLB, OBJ, texture atlas with PBR maps |
| `i2d` | Model manifest, downloads, hardware detection, background removal, TripoSR in ONNX Runtime |
| `codegen` | T-shirts from the patterns of the mockup engine in `/engine`, OpenSCAD runner |
| `skills` | Loading, checking and installing skill packs |
| `license` | Ed25519 JWT, offline |
| `studio` | One service for all three front ends: library, cache, generation, refining, usage log, registration in clients |
| `mcp-server` | Five tools, schemas on demand |
| `cli` | `apparel-studio` |

`crates/studio` is not in the original plan. Without it the CLI, the MCP server and the desktop application would each hold a copy of the same steps.

## Road of a picture

1. `preprocess`: U2-Net cuts the subject out, unless the picture already has a transparent background. The subject fills 85 % of a 512 px square on grey.
2. `backend/triposr`: the encoder makes three planes of features, the decoder turns points into density and colour. A coarse grid finds the blocks with a surface, only those are sampled finely.
3. `mesh/surface`: marching tetrahedra. The surface is closed by construction.
4. `studio::finish`: specks go away, simplification, smoothing, repair, placing on the plate in millimetres.
5. `validate`: the report with instructions for `refine_3d`, then checks of the preset.

## Conventions

- Millimetres, +Z up, the front faces -Y, the lowest point is at 0. GLB is converted to metres and +Y up, as its specification says.
- Meshes use `f64`. Hash maps whose order could reach a result are not used. The same mesh exports to the same bytes.
- Nothing on a mesh is random and parallel work never changes a result. The model itself may differ in the last bits between processors, because ONNX Runtime picks instructions by the processor.

## Data

`~/.apparel-studio`, or `APPAREL_STUDIO_HOME`:

| Path | Content |
| --- | --- |
| `models/` | Downloaded weights and ONNX Runtime |
| `cache/` | Raw models of pictures, 5 GB, the least recently used go first |
| `library/<mesh_id>/` | `mesh.bin` and `entry.json` with the source and the parent |
| `skills/` | Installed packs |
| `exports/` | Files saved without a path |
| `logs/usage.jsonl` | Sizes of MCP messages, never their content |
| `settings.json`, `license.jwt` | |

The library is a folder of JSON files instead of SQLite. Listing hundreds of models takes milliseconds, nothing can lock it, and the installer needs no C library. With tens of thousands of models an index would pay off.

## Commands for the interface

`window.__TAURI__.core.invoke(name, args)`, argument names in camelCase:

| Command | Arguments | Result |
| --- | --- | --- |
| `generate_3d` | `imagePath?`, `preset`, `options?` | summary with `mesh_id`; event `generate-progress` |
| `save_picture` | the bytes instead of the arguments: `invoke("save_picture", uint8Array)` | path for `imagePath` |
| `refine_3d` | `meshId`, `instruction` | summary |
| `preview_mesh` | `meshId` | `ArrayBuffer` with a GLB |
| `validate_mesh` | `meshId`, `limits?` | report |
| `export_mesh` | `meshId`, `format` (`stl`, `3mf`, `glb`, `obj`), `options?` | path |
| `list_library` | | entries, newest first |
| `get_gpu_info`, `get_models_status` | | |
| `download_model`, `delete_model` | `id` | event `download-progress` `{model, file, done, total}` |
| `list_skills`, `reload_skills` | | `{packs, errors}` |
| `get_token_stats` | | `{requests, tokens, tokens_saved, baseline}` |
| `get_license` | | `{state}`: `unused`, `missing`, `valid`, `invalid` |
| `get_mcp_config` | | state of clients and the JSON to copy |
| `register_mcp` | `client`: `claude-code`, `claude-desktop`, `chatgpt` | sentence for the user |
| `wizard_state`, `finish_wizard` | | hardware, model, clients |
| `set_update_channel` | `channel`: `stable`, `beta` | |
| `check_update`, `install_update` | | event `update-progress` `[done, total]` |

Errors are sentences meant for the user.

## Security

- No command of the server makes a network request. Only `models download` and updates do, both started by the user.
- Downloads are checked against SHA-256 in the manifest before they get their final name.
- OpenSCAD code comes from an AI model. The language cannot run programs or write files, and words that read files are refused. It runs for 180 seconds at most.
- Blender Python is not supported. It can do anything the user can, so running generated code would need a sandbox first.
- `export_mesh` writes where the AI model asks, but replaces an existing file only with `overwrite`.
- A skill pack is instructions for an AI model. Install only packs you would trust with that. Their Python scripts run only with `--run-scripts`.
