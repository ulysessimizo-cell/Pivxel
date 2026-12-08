---
name: pixel-art
description: >-
  Create, edit, animate, lint, and export true grid-exact pixel art sprites,
  icons, tilesets, and animations live in Pivxel over MCP using a multi-reference
  art-direction workflow. Use when the user asks to draw pixel art, design game
  sprites, make sprite sheets or animated GIFs, build tilemaps, or edit .pivxel
  projects.
---

# Pixel Art Studio (Pivxel MCP)

Use this skill to create crisp, game-ready pixel art live in **Pivxel** via the
`pivxel` MCP server (`http://127.0.0.1:3847/mcp`).

Read [references/pixel-craft.md](./references/pixel-craft.md) when planning
complex shading, curves, selective outlines (`sel-out`), or choosing between
`16x16`, `32x32`, and `64x64` scale conventions.

## Prerequisites

1. Ensure the Pivxel desktop app is running (`c:\Projects\PixVel\bin\pivxel.exe`).
2. Verify health if MCP calls fail: `GET http://127.0.0.1:3847/health` returns
   `{"app":"pivxel","port":3847,"status":"ok"}`.

## Mandatory Workflow (Ask Mode -> Research Refs -> Synthesize -> Block Clusters -> Shade -> Inspect -> Export)

### 0. Ask the User: Auto vs. Manual Co-Design (Mandatory for New Art)
Before drawing a new sprite, **always ask the user first** if they want to:
- **Choose manually (step-by-step):** Walk through **Silhouette**, **Details &
  Materials**, and **Color Palette** **one at a time**, showing researched
  reference images as choices—and letting the user send/upload their own
  specific reference image at any step.
- **Let the agent decide everything (Auto):** Research references, synthesize
  silhouette/details/palette automatically, and draw immediately.

### 1. Gather & Study Multiple Online Reference Images (Mandatory for New Art)
Before placing a single pixel on a new subject, run the **`art-direction`**
workflow (`C:\Users\ulyse\.gemini\config\skills\art-direction\SKILL.md`):
- Run `fetch_refs.py` with **2–4 distinct queries** (subject anatomy/form,
  construction/material details, lighting/color mood) plus an optional `--lospec`
  palette slug into `<artifactDir>/scratch/refs/<asset_name>`:
  ```powershell
  & "C:\Users\ulyse\AppData\Local\Programs\Python\Python312\python.exe" `
    "C:\Users\ulyse\.gemini\config\skills\art-direction\scripts\fetch_refs.py" `
    --out "<artifactDir>/scratch/refs/<asset_name>" `
    --per-query 2 `
    --lospec endesga-32 `
    "<subject form query>" "<material/detail query>" "<color/mood query>"
  ```
- Visually inspect `<out>/moodboard.png` via `read_file`!
- Synthesize **multiple references** by role—never blindly copy a single image:
  - **Ref A:** Outer silhouette & proportions (must read in solid black).
  - **Ref B:** Shape language & structural joints/collars/folds.
  - **Ref C + Lospec:** Color temperature, 60–30–10 balance, and hue-shifted ramps.
- **Attach References to the `.pivxel` Project (Mandatory):** Call
  `add_reference(path, title, role, notes, source_url, swatches)` for each key
  reference PNG you synthesized from (e.g., `role: "silhouette"`, `"palette"`,
  `"details"`). They are embedded inside the `.pivxel` file and viewable/sampleable
  anytime in Pivxel's **Refs** gallery (`list_references`, `pin_reference`).
- *Optional Canvas Guide:* Pass `pin_under_canvas: true` on `add_reference` (or
  call `pin_reference(index)`) to project a primary proportion PNG under the
  canvas and compare side-by-side via `preview(reference: "side")`.

### 2. Plan Canvas, Layers & Hue-Shifted Palette
- Pick an integer canvas (`16x16` micro-icon, `32x32` / `32x40` standard sprite,
  `48x48` / `64x64` detailed asset) and call `create_canvas`.
- Build a tight palette (6–20 colors) using `set_palette` and/or `color_ramp`:
  - **Value hierarchy:** Distinct dark, midtone, and highlight per material.
  - **Hue shifting:** Shift shadows **cooler** (blue/purple/teal, rich saturation)
    and highlights **warmer** (yellow/orange, slightly desaturated).
- Organize layers with `manage_layer` when helpful (e.g., `silhouette`, `details`, `fx`).

### 3. Block Pixel Clusters (Silhouette First)
- Block large solid color **clusters** first using `draw_map`, `draw_ellipse`,
  `draw_rect`, `draw_line`, `fill_rect`, `flood_fill`, and `mirror`.
- **No orphan pixels** (isolated 1px noise) and avoid weak diagonal-only lines
  where orthogonal thickness is needed.
- **Smooth curves & diagonals (no jaggies):** Keep step lengths consistent or
  monotonically progressing (e.g. `1-2-3` or steady `2:1`, never `3-1-4-1`).

### 4. Apply Directional Form Lighting & Outlines
- **Form lighting over pillow shading:** Light planes from a consistent light
  direction (usually `top-left`) via `shade(light: "top-left")` and manual
  cluster refinement (`set_pixels` / `draw_map`)—never concentric rings hugging
  the border at `32x32`+.
- **Outlines & Sel-out:** Use `outline` with a deep hue-tinted dark (e.g. deep
  indigo/espresso rather than pure `#000000`), or apply selective outlining
  (`sel-out`) by lightening outline pixels on lit upper edges.

### 5. Visually Inspect & Lint Loop (Mandatory)
- Call `preview(grid: true, rulers: true, scale: 8, reference: "side")` and
  **view the returned PNG file with `read_file`**!
- Check silhouette clarity: does it actually look like the intended object at a
  glance, or did a proportion slip (e.g., axe reading like a shovel)? Compare
  against `moodboard.png`.
- Call `lint(check_palette: true)` to catch stray specks, L-shaped `double_corner`
  jaggies, semi-transparent pixels, and near-duplicate colors.
- Refine and re-run `preview` + `read_file` until clean.

### 6. Animate, Save & Export
- **Animate (when requested):** `duplicate_frame` / `add_frame`, `select_frame`,
  `shift_layer`, `transform`, `set_fps` (`6–12` FPS), and inspect all frames
  with `preview(frames: "all")` + `read_file`.
- **Save & Export:** `save_project` (`.pivxel`), `export_png`,
  `export_sprite_sheet`, `export_gif`, or `export_cur`. Clear any temporary
  canvas reference with `clear_reference` when done if not wanted in the workspace view.
