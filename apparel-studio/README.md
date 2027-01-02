# Apparel Studio

A picture, a clothing pattern or a few lines of OpenSCAD become a closed model for a 3D printer. It runs on your computer and your own AI application controls it through MCP. No picture and no model leaves the computer.

## From a clone to the first STL

1. Install [Rust](https://rustup.rs), then `git clone https://github.com/marcokrystyn/3D-studio-for-ai-models && cd 3D-studio-for-ai-models/apparel-studio`
2. `cargo install --path crates/cli --locked`
3. First STL, without any model: `apparel-studio generate --preset tee-pattern --cut oversized -o tee.stl`
4. Download what your computer can run: `apparel-studio models list`, then `apparel-studio models download triposr-int8` (0.6 GB)
5. STL from a picture: `apparel-studio generate fixtures/mug.png -o mug.stl`

## With Claude

```
apparel-studio register claude-code
```

Then in a new conversation: "Make a printable model 80 mm tall from C:\pictures\mug.png and save it as 3MF."

## More

| | |
| --- | --- |
| [Architecture](docs/ARCHITECTURE.md) | how it fits together, commands for the interface |
| [MCP tools](docs/MCP_TOOLS.md) | the five tools and the language of `refine_3d` |
| [Skill packs](docs/SKILL_PACK_FORMAT.md) | how to add a product |
| [Models](docs/MODELS.md) | what runs where, licences |
| [Tokens](docs/TOKEN_OPTIMIZATION.md) | how the savings were measured |
| [Build](docs/BUILD.md) | installers, releases, keys |
