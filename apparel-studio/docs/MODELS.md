# Models

Weights are never part of the repository or the installer. `models/manifest.json` has the address, size and SHA-256 of every file.

| Id | Licence | State |
| --- | --- | --- |
| `triposr` | MIT | works, 1.9 GB, needs about 7.5 GB of memory |
| `triposr-int8` | MIT | works, 0.6 GB, needs about 4 GB of memory, slightly less precise |
| `hunyuan3d-mini` | Tencent community licence | **blocked** |
| `trellis` | MIT | **not in this version** |

**Hunyuan3D-2 mini** has a licence that does not apply in the European Union, the United Kingdom and South Korea and forbids using the model or its results there. A company from the EU cannot ship it, and its users could not use it. Only a separate agreement with Tencent would change that.

**TRELLIS** may be used, but needs an NVIDIA GPU with 16 GB and sparse CUDA operators that ONNX Runtime lacks. Some of its usual companions have non-commercial licences. It would need a Python sidecar and a computer to test it on.

## Choice

| Computer | Model |
| --- | --- |
| 7.5 GB of memory or more | `triposr` |
| 4 GB or more | `triposr-int8` |
| less | none, parametric presets still work |

The plan chose by GPU memory. The two models for stronger cards are not available, so every card gets TripoSR for now. `--model` forces another one.

## CUDA

The downloaded ONNX Runtime uses the processor. For an NVIDIA card install the GPU build of ONNX Runtime 1.24 or newer with its CUDA libraries and point to it:

```
APPAREL_STUDIO_ORT=/path/to/libonnxruntime.so
```

This path exists in the code but nobody has tested it on a real card.

There is no ONNX Runtime 1.32 for Macs with an Intel processor, so pictures do not work there. Patterns and OpenSCAD do.

## Managing

```
apparel-studio models list
apparel-studio models download triposr-int8
apparel-studio models remove triposr-int8
```

An interrupted download continues where it stopped. A file with a wrong checksum is thrown away. Downloads use `curl`, which Windows 10, macOS and nearly every Linux have.

## Sources

- TripoSR, Tripo AI and Stability AI, MIT. ONNX export by `fernandotonon/QtMeshEditor-triposr-onnx`, pinned to one revision.
- U2-Net, Apache 2.0, in the ONNX export of `rembg` (MIT).
- ONNX Runtime, Microsoft, MIT.
