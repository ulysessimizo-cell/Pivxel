# Pivxel

**Pixel-art studio for AI Agents.** Pivxel is a pixel-art studio where AI agents draw *real*, grid-exact pixel art over MCP, live in a desktop editor you can also draw in yourself.

![Pivxel editor with a frog sprite drawn by an AI agent over MCP](ExampleAssets/editor.png)

<p align="center">
  <img src="ExampleAssets/animation.gif" alt="Animated frog jumping, drawn and animated by an AI agent in Pivxel" width="192">
</p>

<sub>The frog was drawn and animated through Pivxel's MCP tools: 32×40, 12 colors, six frames of squash-and-stretch, exported straight from Pivxel as a GIF.</sub>

<p align="center">
  <img src="ExampleAssets/koala.png" alt="Koala holding a eucalyptus leaf, drawn in Pivxel" width="128">
  <img src="ExampleAssets/Sloth.png" alt="Sloth hanging from a branch, drawn in Pivxel" width="128">
  <img src="ExampleAssets/sprite.png" alt="Frog with a lily-pad hat, drawn in Pivxel" width="128">
</p>

<sub>More sprites drawn over MCP in Pivxel. The editable `.pivxel` projects are in [`ExampleAssets`](ExampleAssets): open them with File → Open.</sub>

## Real pixel art, not "pixel-art style"

AI image generators paint pictures that only *look* like pixel art. Up close the "pixels" are different sizes, edges are blurred, there are hundreds of near-identical colors, and nothing lines up with a grid, so you can't drop it into a game.

Pivxel gives AI agents an actual pixel canvas instead:

- **Exact pixels:** every pixel is placed on an integer grid (1×1 up to 512×512), with no anti-aliasing or smearing.
- **Limited palettes:** sprites use a small, deliberate set of colors, like hand-made game art.
- **Agents can see their work:** `preview` returns the canvas scaled up with a grid and coordinate rulers, so the agent draws, looks, fixes and looks again.
- **Cleanup like an artist:** `lint` finds stray pixels, doubled corners in outlines and near-duplicate colors.
- **Game-ready output:** export lossless PNGs, sprite sheets, animated GIFs or Windows `.cur` cursors at 1×, 2×, 4× or 8×, ready for any engine, a devlog or further editing in other pixel tools.

Pivxel is written in Rust (`winit` + `wgpu`, with its own pixel-perfect UI). It connects to any MCP-compatible AI agent over standard MCP, so no API key is needed.

---

## Features

- **True Integer Pixel Canvas**: Crisp nearest-neighbor rendering (`1x1` up to `512x512`), checkerboard transparency backdrop, toggleable `1x1` pixel grid overlay, cursor-centered zoom, and smooth panning.
- **Manual Drawing Tools & Shortcuts**: Pencil (`B`), Eraser (`E`), Eyedropper (`I`, or hold `Alt`), Bucket Fill (`G`), Line (`L`), Rectangle (`U`) and Ellipse (`O`) with live preview (`Shift` snaps to 45° / squares / circles, `Ctrl` fills), undo/redo history (up to 100 steps), active color hex input, and editable swatch palette.
- **Selection & Move**: Marquee select (`M`), Move (`V`) with drag or arrow-key nudges (`Shift` = 8 px), cut / copy / paste / delete (`Ctrl+X / C / V`, `Del`), select all / deselect (`Ctrl+A / D`, `Esc`). Drawing tools stay inside the selection.
- **Layers & Multi-Frame Animation**: Synchronized layer stack across frames (create, select, show/hide/toggle visibility, delete) plus a multi-frame timeline with add/duplicate/delete frame, `1–24` FPS playback preview, and Porter-Duff `source-over` alpha compositing.
- **Onion Skinning, Layer Opacity & Locks**: See the previous (red) and next (blue) frames while animating, set per-layer opacity, and lock layers so stray strokes can't touch them.
- **Built-in MCP Server & Live Bridge**: Exposes Streamable HTTP (`POST /mcp`), legacy HTTP+SSE (`GET /sse` + `POST /message`), stdio (`--mcp-stdio`), and a lightweight stdio-to-HTTP bridge (`--mcp-bridge`) so AI clients attach to your open Pivxel GUI window without spawning duplicate windows. AI agents can control frames, FPS, undo/redo, inspection, and PNG export directly.
- **Animated GIF Export**: Looping GIFs of every frame with exact colors (no dithering or smearing for sprites up to 255 colors), transparency, and timing taken from the animation FPS.
- **Cursor Export**: Turn any frame into a real Windows `.cur` mouse cursor with full alpha and a hotspot you choose. Pivxel's own tool cursors were drawn in Pivxel over MCP (`assets/cursors/cursors.pivxel`).
- **Lossless Game-Dev Export**: Export single frames or multi-frame sprite sheets (configurable column count) as lossless `.png` files with `1x`, `2x`, `4x`, or `8x` nearest-neighbor scaling.
- **AI That Can See Its Work**: The `preview` MCP tool returns an image of the canvas with a pixel grid and coordinate rulers, and `lint` flags stray pixels, doubled corners and near-duplicate colors. Shape, mirror, outline, color-ramp and text-map (`draw_map`) tools let an assistant draw whole sprites in a few calls.
- **Reference Images & Project Reference Gallery**: Load a PNG as a locked, semi-transparent guide under the canvas, or embed multiple reference images with roles and swatches directly inside `.pivxel` projects via the **Refs** gallery.
- **Home Tab, Menus & Projects**: File / Edit / Sprite / Layer / Frame / View menus, a Home tab with recent files and folders, and `.pivxel` project save/open (Ctrl+N / O / S / E).
- **New Sprite Dialog & Color Modes**: Size presets, RGBA / Grayscale / Indexed color modes (grayscale converts drawn colors, indexed snaps to the palette) and transparent / white / black / custom backgrounds.
- **HSV Color Wheel**: Hue ring with a saturation/brightness square, synced with the palette, eyedropper and hex input.
- **Shading**: A Shade brush (`D`) that steps pixels darker or lighter along the palette, and a `shade` MCP tool that lights whole sprites from a direction with hue-shifted shadows.
- **Preferences** (`Ctrl+,`): UI scale 1x-4x, grid strength, checkerboard colors, colorblind-friendly onion-skin colors, default new-sprite size and FPS, MCP server on/off and port, a one-click MCP config copy button, and autosave.
- **Tilemaps**: Tilemap layers that share one tileset (Layer > New Tilemap Layer, or Convert to Tilemap to cut an image into deduplicated tiles). Paint tiles with Pencil, Eraser, Line, Rect and Bucket, edit a tile and every copy updates, flip and rotate tiles (`X` / `Y` / `R`), animate tiles, and auto-tile with 16-tile terrains that pick edges and corners for you. Exports a tileset PNG plus a Tiled `.tmj` map for Godot, Unity and MonoGame.
- **Symmetry Drawing**: Turn on `MX` (`H`) and/or `MY` (`J`) in the toolbar and Pencil, Eraser, Shade, Line, Rectangle and Ellipse strokes are mirrored across the canvas center, with a dashed guide showing the axes. It is off on tilemap layers.
- **Rotate & Scale Selections**: The Transform menu rotates 90° / 180°, flips, doubles or halves the selection (or the whole layer when nothing is selected), and Rotate / Scale… takes any angle or exact size. Free rotation is RotSprite-style (Scale2x, nearest-neighbor rotate, shrink), so edges stay crisp and no new colors appear.
- **Palette Import & Export**: Load and save palettes as GIMP / Aseprite `.gpl`, JASC `.pal` or plain `.hex` (what Lospec downloads) from the palette panel or the Sprite menu.

---

## Installation & Building from Source

Requires the Rust toolchain (`cargo` / `rustc`).

```bash
git clone https://github.com/Pivxel/Pivxel.git
cd Pivxel

# Build release binary (target/release/pivxel or target/release/pivxel.exe)
cargo build --release

# Or run directly in development mode
cargo run
```

---

## CLI Reference

| Command / Flag | Description |
|---|---|
| `pivxel` | Launches the desktop GUI and starts the built-in MCP HTTP/SSE server on `127.0.0.1:3847`. |
| `--mcp-port <PORT>` | Sets the port for the HTTP/SSE MCP server (GUI mode) or the bridge target port (default: `3847`). |
| `--mcp-stdio` | Runs Pivxel as a headless stdio MCP server (no GUI window). |
| `--mcp-bridge` | Runs a headless stdio-to-HTTP MCP bridge that forwards JSON-RPC calls to an already-running Pivxel GUI window without spawning a duplicate window. |
| `--mcp-url <URL>` | Overrides the full target URL used by `--mcp-bridge` (e.g., `http://127.0.0.1:3847/mcp`). |
| `--no-mcp-http` | Disables the local HTTP/SSE MCP server when launching the GUI. |

When running in GUI mode, Pivxel also exposes `GET /health` on `http://127.0.0.1:<port>/health` returning `{"status":"ok","app":"pivxel","port":<port>}`.

---

## Connecting an AI Agent (MCP)

Start the Pivxel window first (`pivxel` or `cargo run`), then connect any MCP-compatible AI agent or IDE to it. Every tool call shows up live on your canvas.

### Streamable HTTP (Recommended)

```json
{
  "mcpServers": {
    "pivxel": {
      "url": "http://127.0.0.1:3847/mcp"
    }
  }
}
```

### Stdio Bridge (For Stdio-Only MCP Clients)

```json
{
  "mcpServers": {
    "pivxel": {
      "command": "C:\\path\\to\\Pivxel\\target\\release\\pivxel.exe",
      "args": ["--mcp-bridge"]
    }
  }
}
```

*(On macOS/Linux, use `/path/to/Pivxel/target/release/pivxel`.)*

If you launched Pivxel on a custom port (e.g. `pivxel --mcp-port 4000`), pass `["--mcp-bridge", "--mcp-port", "4000"]` (or `["--mcp-bridge", "--mcp-url", "http://127.0.0.1:4000/mcp"]`).

To run Pivxel headless with no window (the agent still draws and previews without opening a GUI), use `"args": ["--mcp-stdio"]` instead.

Use `/sse` instead of `/mcp` for clients that only support the older HTTP+SSE transport. Vision-capable models get the most out of `preview`.

---

## MCP Tool Reference

Pivxel exposes 46 MCP tools over JSON-RPC 2.0 (`tools/list` and `tools/call`). Colors accept `"transparent"` or `#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA` hex strings (with or without `#`).

| Tool | Parameters | Description |
|---|---|---|
| `create_canvas` | `width` *(integer, `1..=512`, required)*, `height` *(integer, `1..=512`, required)*, `bg_color` *(string, optional, default `"transparent"`)*, `preserve_existing` *(boolean, optional, default `false`)* | Initializes a new integer pixel canvas or resizes the existing canvas (`preserve_existing: true`) while preserving overlapping top-left pixels across all frames and layers. |
| `set_pixels` | `pixels` *(array of `{ x: integer, y: integer, hex: string }`, required)* | Validates all hex colors upfront and draws crisp pixels on the active frame's active layer in a single undoable step. Out-of-bounds coordinates are clipped and reported. |
| `fill_rect` | `x` *(integer, required)*, `y` *(integer, required)*, `w` *(integer `>= 0`, required)*, `h` *(integer `>= 0`, required)*, `hex` *(string, required)* | Fills the clamped integer rectangle `[x, x + w) x [y, y + h)` on the active layer with `hex`. |
| `flood_fill` | `x` *(integer, required)*, `y` *(integer, required)*, `hex` *(string, required)* | Performs a 4-connected iterative flood fill starting at `(x, y)` on the active layer. Returns an error if `(x, y)` is out of bounds. |
| `set_palette` | `colors` *(non-empty array of hex color strings, required)* | Replaces the document color palette with the given cohesive set of colors. |
| `manage_layer` | `action` *(string, required)*, `name` *(string, required)* | Manages layers consistently across all frames. Supported `action` values: `create` / `add`, `select` / `switch` / `activate`, `toggle_visibility` / `toggle`, `show`, `hide`, `delete` / `remove`. |
| `add_frame` / `duplicate_frame` / `delete_frame` | none | Add, duplicate, or delete animation frames. |
| `select_frame` | `index` *(integer, required)* | Select a zero-based animation frame. |
| `set_fps` | `fps` *(integer, 1..24, required)* | Set animation playback speed. |
| `undo` / `redo` | none | Navigate the document edit history. |
| `export_png` | `path` *(string, required)*, `frame_index`, `scale` *(optional)* | Export a frame as a lossless nearest-neighbor PNG. |
| `export_sprite_sheet` | `path` *(string, required)*, `scale`, `columns` *(optional)* | Export all frames as a lossless sprite-sheet PNG. |
| `save_project` / `load_project` | `path` *(string, required)* | Save or restore an editable JSON project containing layers, frames, palette, and FPS. |
| `get_canvas_state` | `include_pixels`, `frame_index`, `include_layer_pixels` *(optional)* | Returns dimensions, frames, FPS, revision, layers, palette, and composited pixel data. A non-active frame can be inspected without changing selection; optional sparse per-layer pixels are available for debugging and iterative edits. |
| `preview` | `frames` (`active`/`all`), `frame_index`, `scale`, `grid`, `rulers`, `reference` (`auto`/`off`/`under`/`side`), `background`, `layer`, `columns` *(all optional)* | Returns a PNG **image** of the canvas scaled up with a pixel grid (bold every 8 px) and x/y coordinate rulers, so the AI can see its work. Can show all frames side by side and the reference image underneath or next to it. |
| `load_reference` / `set_reference` / `clear_reference` | `path`, `x`, `y`, `opacity` (0..1), `visible` | Locked reference PNG drawn under the canvas in the GUI and in previews; never exported or edited. Loading returns the colors it uses. |
| `import_image` | `path` *(required)*, `x`, `y`, `layer`, `fit_canvas` | Paste a PNG onto a layer to edit it (e.g. make a variant of an existing sprite). |
| `draw_map` | `rows` *(array of strings)*, `legend` *({char: hex})*, `x`, `y` | Paint a block from text, one character per pixel; `.`/space leave pixels untouched. |
| `draw_line` / `draw_rect` / `draw_ellipse` | points or box + `hex`, `filled`, `closed` | Clean 1px lines, polylines, rectangles and symmetric ellipses. |
| `mirror` / `flip_layer` / `shift_layer` | `axis`, `reverse`, `center` / `axis` / `dx`, `dy`, `wrap` | Symmetry, flips and moving layer content. |
| `outline` | `hex`, `outside`, `diagonal` | 1px outline around every shape on the active layer. |
| `replace_color` | `from`, `to`, `all_frames` | Exact color swap (recolors, palette swaps). |
| `color_ramp` | `hex`, `steps`, `hue_shift`, `contrast`, `add_to_palette` | Hue-shifted shading ramp, dark to light. |
| `shade` | `light` (`top-left`, `top`, ... `bottom-right`), `width` (1..8), `highlight`, `only`, `skip`, `add_to_palette` | Shades flat color areas from a light direction: a hue-shifted darker band on the far side and an optional highlight on the lit edge. Reuses close palette colors; skips very dark outline colors. One undo step. |
| `export_gif` | `path` *(required)*, `scale` *(1..8)* | Looping animated GIF of all frames with exact colors (up to 255) and 1-bit transparency; frame delay comes from the FPS. |
| `export_cur` | `path` *(required)*, `hotspot_x`, `hotspot_y`, `scale` *(1..8, default 2)*, `frame_index` | Windows `.cur` cursor (32-bit with alpha) from one frame; the hotspot is the pixel that clicks, and the scaled size must fit 256×256. |
| `lint` | `target`, `frame_index`, `check_palette`, `max_issues` | Finds stray pixels, specks, L-shaped double corners, semi-transparent pixels, near-duplicate and off-palette colors, with coordinates. |
| `transform` | `op` *(rotate_cw, rotate_ccw, rotate_180, flip_x, flip_y, rotate, scale)*, `angle`, `width`, `height`, `x`, `y`, `w`, `h` | Rotate, flip or scale the selection (or the whole active layer) as one undo step. `rotate` takes any angle with RotSprite-style crisp edges; `scale` is nearest-neighbor to an exact size. x, y, w, h select the region first. |
| `load_palette` | `path` *(required)* | Replace the palette from a `.gpl`, JASC `.pal` or `.hex` file. |
| `save_palette` | `path` *(required)*, `format` *(gpl, pal, hex; default from extension)* | Write the palette to a file. |

---

## Editor Controls & Export

### Tools & Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `B` | **Pencil** tool (continuous integer Bresenham line strokes on drag) |
| `E` | **Eraser** tool (clears pixels to transparent) |
| `I` | **Eyedropper** tool (samples visible composited non-transparent color) |
| `G` | **Bucket Fill** tool (4-connected flood fill) |
| `D` | **Shade** brush (steps each pixel one shade darker along the palette, `Shift` lightens) |
| `X` / `Y` / `R` | On a tilemap layer: flip the brush tile horizontally / vertically, rotate it 90° |
| `Ctrl+,` | **Preferences** |
| `Ctrl+Z` | **Undo** |
| `Ctrl+Y` / `Ctrl+Shift+Z` | **Redo** |
| `Space` | Toggle animation **Play / Pause** (or hold + drag to pan the canvas) |
| Middle / Right Mouse Drag | **Pan** canvas viewport |
| Mouse Wheel | **Zoom** toward cursor |

### Animation Timeline & Export

- **Timeline Panel**: Add, duplicate, select, or delete frames; toggle Play/Pause; adjust playback speed from `1` to `24` FPS.
- **Export Modal**:
  - **Single Frame PNG**: Exports the active (or selected) composited frame as a lossless PNG.
  - **Sprite Sheet PNG**: Composites all frames into a lossless PNG grid with configurable column count (defaults to a horizontal strip when unset).
  - **Nearest-Neighbor Scaling**: Choose `1x`, `2x`, `4x`, or `8x` integer scaling with zero blurring or anti-aliasing.

---

## License

Licensed under the [MIT License](LICENSE) (`Copyright (c) 2026 Pivxel Contributors`).
