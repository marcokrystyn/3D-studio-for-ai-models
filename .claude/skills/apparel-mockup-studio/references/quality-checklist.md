# QA Checklist — Apparel Mockup

Pass every item before delivering an image.

- [ ] Garment silhouette matches the brief (fit, sleeve length, hem).
- [ ] Colorway matches the supplied HEX within reasonable tolerance.
- [ ] Fabric reads as the specified family (weave visible at product scale).
- [ ] Folds appear where gravity and tension would put them — not random noise.
- [ ] Print sits on the fabric, curves with it, and compresses at fold ridges.
- [ ] Print scale is correct (default: ~1/3 of visible torso width for chest).
- [ ] Ink edges are clean and follow the weave; no floating sticker look.
- [ ] No extra artwork, labels, hands, or people unless requested.
- [ ] Lighting direction is consistent across a turnaround set.
- [ ] No plastic sheen on cotton; no blurry over-denoised texture.

## Who checks what

The studio page measures these after every render and shows the result:
colorway (ΔE below 6 on the lit fabric, below 8 for near-white), burnt highlights, print clear of seams,
collar and hem, print visible from the chosen angle, print resolution, print
contrast. The engine guarantees identical exposure across a turnaround set.

Check by eye: silhouette, fold placement, overall realism. For images from an
external generator check every item by eye, nothing is measured there.
