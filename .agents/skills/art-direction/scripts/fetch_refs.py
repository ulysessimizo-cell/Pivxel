#!/usr/bin/env python3
"""Fetch multiple online reference images & palettes, convert to PNG, extract
dominant hex swatches, and stitch a labeled moodboard contact sheet.

Sources (no API keys required):
  - Wikimedia Commons Action API (real-world photos, museum artifacts, nature)
  - Openverse Image API (CC-licensed art, photography, Smithsonian/Met/Flickr)
  - Lospec Palette JSON endpoint (curated pixel-art palettes by slug)
"""

from __future__ import annotations

import argparse
import io
import json
import math
import os
import re
import sys
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

from PIL import Image, ImageDraw, ImageFont

USER_AGENT = "AntigravityArtDirectionSkill/1.0 (https://github.com/Pivxel/Pivxel; local educational research)"


def http_get_json(url: str, timeout: float = 12.0) -> Any:
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT, "Accept": "application/json"})
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return json.loads(resp.read().decode("utf-8", errors="replace"))


def http_get_bytes(url: str, timeout: float = 15.0) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return resp.read()


def search_wikimedia(query: str, limit: int = 3) -> list[dict[str, str]]:
    params = urllib.parse.urlencode(
        {
            "action": "query",
            "generator": "search",
            "gsrnamespace": "6",
            "gsrsearch": f"{query} filetype:bitmap",
            "gsrlimit": str(max(limit * 2, 6)),
            "prop": "imageinfo",
            "iiprop": "url|mime",
            "iiurlwidth": "512",
            "format": "json",
        }
    )
    url = f"https://commons.wikimedia.org/w/api.php?{params}"
    results: list[dict[str, str]] = []
    try:
        data = http_get_json(url)
        pages = data.get("query", {}).get("pages", {})
        for page in pages.values():
            infos = page.get("imageinfo") or []
            if not infos:
                continue
            info = infos[0]
            mime = info.get("mime", "")
            if not any(k in mime for k in ("jpeg", "png", "webp", "gif")):
                continue
            img_url = info.get("thumburl") or info.get("url")
            if not img_url:
                continue
            title = re.sub(r"^File:", "", page.get("title", "")).rsplit(".", 1)[0]
            results.append(
                {
                    "source": "wikimedia",
                    "query": query,
                    "title": title[:80],
                    "image_url": img_url,
                    "page_url": info.get("descriptionurl", img_url),
                }
            )
            if len(results) >= limit:
                break
    except Exception as exc:
        print(f"[warn] Wikimedia search failed for '{query}': {exc}", file=sys.stderr)
    return results


def search_openverse(query: str, limit: int = 3) -> list[dict[str, str]]:
    params = urllib.parse.urlencode({"q": query, "page_size": str(max(limit * 2, 6))})
    url = f"https://api.openverse.org/v1/images/?{params}"
    results: list[dict[str, str]] = []
    try:
        data = http_get_json(url, timeout=4.0)
        for item in data.get("results", []):
            img_url = item.get("thumbnail") or item.get("url")
            if not img_url:
                continue
            ext = img_url.lower().split("?")[0]
            if ext.endswith(".svg"):
                continue
            results.append(
                {
                    "source": "openverse",
                    "query": query,
                    "title": (item.get("title") or query)[:80],
                    "image_url": img_url,
                    "page_url": item.get("foreign_landing_url") or img_url,
                }
            )
            if len(results) >= limit:
                break
    except Exception as exc:
        print(f"[warn] Openverse search failed for '{query}': {exc}", file=sys.stderr)
    return results


def search_artic(query: str, limit: int = 2) -> list[dict[str, str]]:
    params = urllib.parse.urlencode(
        {
            "q": query,
            "limit": str(max(limit * 2, 4)),
            "fields": "id,title,image_id",
        }
    )
    url = f"https://api.artic.edu/api/v1/artworks/search?{params}"
    results: list[dict[str, str]] = []
    try:
        data = http_get_json(url, timeout=6.0)
        for item in data.get("data", []):
            image_id = item.get("image_id")
            if not image_id:
                continue
            img_url = f"https://www.artic.edu/iiif/2/{image_id}/full/400,/0/default.jpg"
            art_id = item.get("id")
            results.append(
                {
                    "source": "artic",
                    "query": query,
                    "title": (item.get("title") or query)[:80],
                    "image_url": img_url,
                    "page_url": f"https://www.artic.edu/artworks/{art_id}" if art_id else img_url,
                }
            )
            if len(results) >= limit:
                break
    except Exception as exc:
        print(f"[warn] ArtIC search failed for '{query}': {exc}", file=sys.stderr)
    return results


def fetch_lospec_palette(slug: str) -> dict[str, Any] | None:
    clean = slug.strip().lower().replace(" ", "-")
    url = f"https://lospec.com/palette-list/{urllib.parse.quote(clean)}.json"
    try:
        data = http_get_json(url)
        colors = [f"#{c.lstrip('#').upper()}" for c in data.get("colors", []) if c]
        if colors:
            return {
                "name": data.get("name", clean),
                "author": data.get("author", ""),
                "slug": clean,
                "url": f"https://lospec.com/palette-list/{clean}",
                "colors": colors,
            }
    except Exception as exc:
        print(f"[warn] Lospec palette '{slug}' fetch failed: {exc}", file=sys.stderr)
    return None


def extract_swatches(img: Image.Image, count: int = 6) -> list[str]:
    rgba = img.convert("RGBA")
    raw_pixels = rgba.get_flattened_data() if hasattr(rgba, "get_flattened_data") else rgba.getdata()
    opaque_pixels = [
        (r, g, b)
        for (r, g, b, a) in raw_pixels
        if a >= 128 and not (r > 245 and g > 245 and b > 245)
    ]
    if not opaque_pixels:
        return ["#808080"]
    sample_w = min(len(opaque_pixels), 4096)
    step = max(1, len(opaque_pixels) // sample_w)
    sampled = opaque_pixels[::step]
    strip = Image.new("RGB", (len(sampled), 1))
    strip.putdata(sampled)
    quant = strip.quantize(colors=count, method=Image.Quantize.MEDIANCUT)
    pal = quant.getpalette() or []
    counts = sorted(quant.getcolors() or [], reverse=True)
    hexes: list[str] = []
    for _, idx in counts:
        base = idx * 3
        if base + 2 < len(pal):
            hx = f"#{pal[base]:02X}{pal[base + 1]:02X}{pal[base + 2]:02X}"
            if hx not in hexes:
                hexes.append(hx)
        if len(hexes) >= count:
            break
    return hexes


def normalize_to_png(raw: bytes, max_dim: int = 512) -> Image.Image:
    img = Image.open(io.BytesIO(raw))
    if getattr(img, "is_animated", False):
        img.seek(0)
    img = img.convert("RGBA")
    w, h = img.size
    if w > max_dim or h > max_dim:
        scale = min(max_dim / w, max_dim / h)
        nw = max(1, int(round(w * scale)))
        nh = max(1, int(round(h * scale)))
        img = img.resize((nw, nh), Image.Resampling.LANCZOS)
    return img


def hex_to_rgb(hx: str) -> tuple[int, int, int]:
    s = hx.lstrip("#")
    return (int(s[0:2], 16), int(s[2:4], 16), int(s[4:6], 16))


def build_moodboard(
    refs: list[dict[str, Any]],
    images: list[Image.Image],
    lospec: dict[str, Any] | None,
    out_path: Path,
) -> None:
    if not refs:
        return
    cols = min(3, len(refs))
    rows = math.ceil(len(refs) / cols)
    cell_w, cell_h = 280, 310
    pad = 16
    pal_h = 64 if lospec else 0
    board_w = pad + cols * (cell_w + pad)
    board_h = pad + rows * (cell_h + pad) + pal_h

    board = Image.new("RGBA", (board_w, board_h), (24, 24, 32, 255))
    draw = ImageDraw.Draw(board)
    font = ImageFont.load_default()

    for idx, (meta, img) in enumerate(zip(refs, images)):
        r, c = divmod(idx, cols)
        x0 = pad + c * (cell_w + pad)
        y0 = pad + r * (cell_h + pad)

        draw.rectangle([x0, y0, x0 + cell_w, y0 + cell_h], fill=(36, 38, 48, 255), outline=(72, 76, 96, 255))

        # Checkerboard thumbnail box
        box_x, box_y, box_w, box_h = x0 + 10, y0 + 26, cell_w - 20, 210
        draw.rectangle([box_x, box_y, box_x + box_w, box_y + box_h], fill=(46, 48, 58, 255))

        iw, ih = img.size
        scale = min(box_w / iw, box_h / ih)
        tw, th = max(1, int(iw * scale)), max(1, int(ih * scale))
        thumb = img.resize((tw, th), Image.Resampling.LANCZOS)
        tx = box_x + (box_w - tw) // 2
        ty = box_y + (box_h - th) // 2
        board.alpha_composite(thumb, (tx, ty))

        label = f"Ref {idx + 1} [{meta['source']}] {meta['query']}"
        draw.text((x0 + 10, y0 + 8), label[:42], fill=(235, 238, 245, 255), font=font)
        draw.text((x0 + 10, box_y + box_h + 6), meta["title"][:42], fill=(170, 176, 195, 255), font=font)

        # Swatch bar
        swatches = meta.get("swatches", [])
        if swatches:
            sw_y = box_y + box_h + 26
            sw_w = (cell_w - 20) // max(1, len(swatches))
            for s_i, hx in enumerate(swatches):
                sx = x0 + 10 + s_i * sw_w
                draw.rectangle(
                    [sx, sw_y, sx + sw_w - 2, sw_y + 28],
                    fill=(*hex_to_rgb(hx), 255),
                    outline=(20, 20, 26, 255),
                )

    if lospec:
        py = pad + rows * (cell_h + pad)
        draw.text(
            (pad, py),
            f"Lospec Palette: {lospec['name']} ({len(lospec['colors'])} colors)",
            fill=(235, 238, 245, 255),
            font=font,
        )
        colors = lospec["colors"]
        sw_w = max(8, (board_w - 2 * pad) // max(1, len(colors)))
        for i, hx in enumerate(colors):
            sx = pad + i * sw_w
            if sx + sw_w > board_w - pad:
                break
            draw.rectangle(
                [sx, py + 18, sx + sw_w - 1, py + 48],
                fill=(*hex_to_rgb(hx), 255),
                outline=(18, 18, 24, 255),
            )

    board.save(out_path, format="PNG")


def main() -> int:
    parser = argparse.ArgumentParser(description="Fetch multiple art reference PNGs and build a moodboard.")
    parser.add_argument("queries", nargs="*", help="2-5 distinct visual reference search queries")
    parser.add_argument("--out", required=True, help="Output directory for reference PNGs, moodboard.png, and manifest.json")
    parser.add_argument("--per-query", type=int, default=2, help="Target images per query (default: 2)")
    parser.add_argument("--max-refs", type=int, default=8, help="Maximum total reference images (default: 8)")
    parser.add_argument("--lospec", default="", help="Optional Lospec palette slug (e.g. endesga-32, sweetie-16, apollo)")
    parser.add_argument("--url", action="append", default=[], help="Optional direct image URL(s) to include")
    args = parser.parse_args()

    out_dir = Path(args.out).resolve()
    out_dir.mkdir(parents=True, exist_ok=True)

    candidates: list[dict[str, str]] = []
    for u in args.url:
        candidates.append(
            {
                "source": "direct",
                "query": "direct_url",
                "title": Path(urllib.parse.urlparse(u).path).name or "direct_ref",
                "image_url": u,
                "page_url": u,
            }
        )

    for q in args.queries:
        wm = search_wikimedia(q, limit=args.per_query)
        ac = search_artic(q, limit=max(1, args.per_query - 1))
        ov = search_openverse(q, limit=1)
        # Interleave sources for diversity
        merged: list[dict[str, str]] = []
        for i in range(max(len(wm), len(ac), len(ov))):
            if i < len(wm):
                merged.append(wm[i])
            if i < len(ac):
                merged.append(ac[i])
            if i < len(ov):
                merged.append(ov[i])
        candidates.extend(merged[: args.per_query + 1])

    seen_urls: set[str] = set()
    saved_refs: list[dict[str, Any]] = []
    saved_imgs: list[Image.Image] = []

    for cand in candidates:
        if len(saved_refs) >= args.max_refs:
            break
        img_url = cand["image_url"]
        if img_url in seen_urls:
            continue
        seen_urls.add(img_url)
        try:
            raw = http_get_bytes(img_url)
            img = normalize_to_png(raw, max_dim=512)
            idx = len(saved_refs) + 1
            slug = re.sub(r"[^a-z0-9]+", "_", cand["query"].lower()).strip("_")[:24] or "ref"
            fname = f"ref_{idx:02d}_{slug}.png"
            fpath = out_dir / fname
            img.save(fpath, format="PNG")
            swatches = extract_swatches(img, count=6)
            entry = {
                "id": idx,
                "file": str(fpath),
                "filename": fname,
                "width": img.size[0],
                "height": img.size[1],
                "source": cand["source"],
                "query": cand["query"],
                "title": cand["title"],
                "image_url": img_url,
                "page_url": cand["page_url"],
                "swatches": swatches,
            }
            saved_refs.append(entry)
            saved_imgs.append(img)
        except Exception as exc:
            print(f"[warn] Skipping image {img_url}: {exc}", file=sys.stderr)

    lospec_data = fetch_lospec_palette(args.lospec) if args.lospec else None
    moodboard_path = out_dir / "moodboard.png"
    if saved_refs:
        build_moodboard(saved_refs, saved_imgs, lospec_data, moodboard_path)

    manifest = {
        "out_dir": str(out_dir),
        "moodboard": str(moodboard_path) if saved_refs else None,
        "reference_count": len(saved_refs),
        "references": saved_refs,
        "lospec_palette": lospec_data,
    }
    manifest_path = out_dir / "manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2), encoding="utf-8")
    print(json.dumps(manifest, indent=2))
    return 0 if (saved_refs or lospec_data) else 1


if __name__ == "__main__":
    raise SystemExit(main())
