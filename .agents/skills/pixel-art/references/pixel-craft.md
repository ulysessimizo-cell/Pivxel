# Pixel-Art Craft & Color Reference

## 1. Pixel Clusters & Line Discipline
- **Cluster Mindset:** Treat the canvas like cut-paper mosaic shapes, not sketchy
  pencil lines. A 3–6 px cluster communicates plane orientation far better than
  scattered 1 px dither dots.
- **Jaggies & Doubles:**
  - *Doubles (`double_corner`):* Two orthogonally adjacent pixels at a 90° bend
    in a 1 px line make thick clumps. Remove the inner corner pixel so diagonal
    steps touch corner-to-corner cleanly.
  - *Jaggies:* Along a curve, run lengths must accelerate or decelerate smoothly
    (`4 -> 2 -> 1 -> 1 -> 2 -> 4`), never bounce (`3 -> 1 -> 3 -> 1` on a curve).

## 2. Resolution Budgets & Shading Philosophy

| Scale | Best For | Lighting & Outline Strategy |
|---|---|---|
| **`16x16`** | Inventory icons, micro-tiles, cursors | Every pixel is structural. High-contrast silhouette; 2–3 shades per material; selective edge darkening (light vignette) helps icons pop on busy HUDs. |
| **`32x32` – `48x48`** | Standard game characters, weapons, props | **True directional form lighting is mandatory.** Pillow shading looks flat and rubbery. Define clear top/front lit planes vs. bottom/back shadow terminators + `sel-out`. |
| **`64x64`+** | Boss sprites, portraits, detailed props | Group values into large readable light/shadow masses first. Add material cues (tight bright speculars on metal/glass, soft broad transitions on cloth/wood) and optional rim/bounce light. |

## 3. Hue-Shifted Color Ramps
Never build ramps by only dragging Brightness/Value up and down:
- **Shadow Direction:** Rotate hue toward **cool ambient sky/bounce tones**
  (indigo, violet, deep teal ~`210°–270°`) and keep moderate-to-high saturation.
- **Highlight Direction:** Rotate hue toward **warm light tones** (golden yellow,
  warm cream ~`40°–65°`) and reduce saturation near peak brightness.
- **Material Specularity:**
  - *Matte (wood, leather, cloth):* Even value steps (`shadow -> mid -> light`).
  - *Metallic / Glossy (steel, gold, gems):* High value contrast—jump directly
    from dark reflection to bright specular edge (`#4B566B -> #EDF5FF`) with a
    secondary bounce tone along the opposite rim.

## 4. Selective Outlining (`Sel-out`)
- Pure `#000000` outlines flatten sprites into stickers.
- Prefer a **shared dark neutral** (e.g., `#181425` deep plum or `#141C24` deep
  slate) or **material-tinted darks** (`sel-out`):
  - Upper/lit outer edges: dark shade of the material (`#3B251E` around lit wood,
    `#2E3A4F` around lit steel).
  - Lower/shadowed outer edges: deepest shared outline dark (`#181425`) to
    anchor weight and cast-shadow grounding.
