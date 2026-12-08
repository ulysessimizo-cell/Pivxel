---
name: art-direction
description: >-
  Multi-reference visual research, moodboarding, silhouette and shape-language
  deconstruction, and hue-shifted color palette design. Use before creating new
  visual art, sprites, pixel art, icons, 3D models, or UI illustrations so
  designs are grounded in real reference images rather than guessed from memory.
---

# Art Direction & Multi-Reference Synthesis

Professional artists never pull designs out of thin air or copy a single image.
Before drawing, modeling, or generating visual assets, gather **multiple online
reference images**, visually inspect them, and synthesize an original design by
assigning each reference a distinct structural or chromatic role.

## Phase 0: Ask the User — Auto vs. Manual Co-Design (Mandatory)

Before locking in any new visual design, **always ask the user first** whether
they want to:
1. **Let the agent decide everything (Auto):** You research references, choose
   the silhouette, details, and color palette yourself, and proceed directly to
   creation.
2. **Choose manually step-by-step (Guided Co-Design):** Walk through each design
   decision **one at a time**, presenting researched reference images as visual
   choices—and explicitly reminding the user they can **send/upload their own
   specific reference image** at any step.

### Guided Co-Design Order (One Decision Per Turn)
Only ask the next step after the user answers the current one:
1. **Silhouette & Proportions:** Fetch candidate references with `fetch_refs.py`,
   present the moodboard/images as numbered choices (e.g., Ref 1 vs. Ref 2 vs.
   Ref 3), or let the user provide their own image.
2. **Details & Materials:** Present construction/material reference options
   (trim, joints, texture, accessories) or accept a user-supplied image.
3. **Color Palette & Mood:** Present extracted reference swatches and/or curated
   Lospec palette options, or accept a user-supplied palette/image.
4. **Confirm & Synthesize:** Summarize the chosen roles and proceed to creation.

## Phase 1: Gather & Inspect Multiple Visual References

1. **Formulate 2–4 Distinct Reference Queries**
   - Do not search only for the literal subject once. Break the subject into
     complementary facets:
     - **Subject / Anatomy / Form:** e.g., `"medieval battle axe"`, `"tree frog"`
     - **Material / Era / Construction:** e.g., `"ornate brass engraving"`, `"nordic wood carving"`
     - **Mood / Color / Lighting:** e.g., `"mossy forest stone"`, or a Lospec palette slug (`--lospec sweetie-16`, `endesga-32`, `resurrect-64`, `apollo`, `oil-6`, `slso8`, `vinik24`)

2. **Fetch Real Reference PNGs & Build a Moodboard**
   - Run the bundled fetcher script ([scripts/fetch_refs.py](./scripts/fetch_refs.py))
     using Python (`C:\Users\ulyse\AppData\Local\Programs\Python\Python312\python.exe`):
     ```powershell
     & "C:\Users\ulyse\AppData\Local\Programs\Python\Python312\python.exe" `
       "C:\Users\ulyse\.gemini\config\skills\art-direction\scripts\fetch_refs.py" `
       --out "<artifactDir>/scratch/refs/<asset_name>" `
       --per-query 2 `
       --lospec endesga-32 `
       "dane axe museum" "nordic iron axe head" "carved oak handle"
     ```
   - The script searches Wikimedia Commons and Openverse, downloads 3–8 real
     reference images, converts every image to `.png` (max 512 px), extracts
     dominant hex swatches per image, fetches any requested Lospec palette,
     writes `manifest.json`, and stitches a labeled **`moodboard.png`**.
   - If open photo archives lack specific stylized game/concept references,
     supplement with the `browser` subagent or `search_web` for style notes.

3. **Visually Inspect the Moodboard (Mandatory)**
   - Call `read_file` on `<out>/moodboard.png` (and individual `ref_*.png` files
     when closer detail is needed).
   - Actually *look* at the proportions, negative space, joint transitions, and
     surface colors before planning your canvas or mesh.

## Phase 2: Role-Based Deconstruction ("Frankensteining", Never Copying)

Write down a brief 4-part **Art Direction Plan** synthesizing multiple references:

1. **Silhouette & Proportions (from Ref A + B)**
   - Test mentally in pure black: does the outer contour read unmistakably at a
     glance? Look for clear negative space (e.g., an axe beard curving away from
     its haft, limbs separated from torso).
2. **Shape Language**
   - **Squares / Rectangles:** Stability, weight, defense, durability.
   - **Circles / Curves:** Organic life, friendliness, bounce, agility.
   - **Triangles / Sharp Angles:** Speed, danger, aggression, precision.
   - Combine intentionally (e.g., sturdy rectangular haft + aggressive triangular beard).
3. **Construction & Material Cues (from Ref B + C)**
   - Identify how parts physically connect (collars, rivets, straps, sockets,
     anatomical joints) and how light behaves on each surface (wide soft
     highlights on matte wood/cloth vs. tight high-contrast speculars on metal/glass).
4. **Color Palette & Value Hierarchy (from Ref Swatches / Lospec)**
   - **60–30–10 Balance:** 60% dominant local color, 30% secondary structural
     color, 10% focal accent (gem, gold trim, glowing eye).
   - **Value Separation:** Every adjacent material must separate cleanly in
     grayscale (at least 3 values per major material: shadow, midtone, highlight).
   - **Hue-Shifted Ramps (Avoid Straight Brightness Sliders):**
     - **Shadows:** Shift hue **cooler** (toward blue, purple, or teal) and keep
       or slightly *increase* saturation so darks look rich, not muddy gray.
     - **Highlights:** Shift hue **warmer** (toward yellow, orange, or pale
       peach) and *decrease* saturation as values approach white.

## Phase 3: Hand Off to Medium Execution

Carry `manifest.json`, the chosen `ref_*.png` paths, and the Art Direction Plan
into the target creation workflow:
- **Pixel Art (Pivxel):** Follow the `pixel-art` skill—load your primary
  proportion PNG via `load_reference` if helpful, set your hue-shifted ramps via
  `set_palette` / `color_ramp`, and compare via `preview`.
- **3D / UI / Illustration:** Keep `moodboard.png` as your visual north star and
  verify your rendered output against the silhouette, proportions, and palette
  established in Phase 2.
