#!/usr/bin/env python3
"""Generate the example images in docs/images/examples from docs/diagrams.md and docs/model.md.

Each example is a ````markdown block that holds a fence and is followed (after at most
one blank line) by an image line `![alt](images/examples/<name>.png)`. The script copies
`fixtures/model` into a temporary workspace, adds one document per example, builds the
documents to PDF with `cargo run --release -p puzzle-cli`, and rasterizes the body pages
with `pdftoppm` at 200 dpi. The pages are cropped to the text area (the `@puzzle/blueprint`
margins: 25 mm left and right, 32 mm top, 26 mm bottom) so headers, footers, page numbers
and background patterns stay out, trimmed of near-white margins with a small padding, and
saved with PNG optimization.

External dependencies:
- Python 3 with Pillow (PIL)
- poppler's `pdftoppm` and `pdftotext`
- the Rust toolchain, to build the workspace's own `puzzle-cli`

Side files that an example names (for example the `apidoc` spec `specs/hub.yml`) live
under `docs/examples/`; the whole directory is copied into every generated document's
`src/` directory.

Run from anywhere: `python3 scripts/doc-images.py`.
"""

from __future__ import annotations

import math
import os
import re
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from dataclasses import dataclass
from pathlib import Path

from PIL import Image, ImageOps

REPO = Path(__file__).resolve().parent.parent
DOCS = REPO / "docs"
FIXTURE = REPO / "fixtures" / "model"
EXAMPLES_SUPPORT = DOCS / "examples"
OUT_DIR = DOCS / "images" / "examples"
DOC_FILES = [DOCS / "diagrams.md", DOCS / "model.md"]

DPI = 200
PAD = 16  # px, about 2 mm at 200 dpi
PAGE_GAP = 24  # px between stacked pages

# @puzzle/blueprint page margins (themes/blueprint/typst/template.typ), in mm.
MARGIN_LEFT_MM = 25.0
MARGIN_RIGHT_MM = 25.0
MARGIN_TOP_MM = 32.0
MARGIN_BOTTOM_MM = 26.0
PAGE_WIDTH_MM = 210.0
PAGE_HEIGHT_MM = 297.0

WRAPPER_OPEN_RE = re.compile(r"^(`{4,})markdown\s*$")
FENCE_RE = re.compile(r"^(?:`{3,}|~{3,})")
IMAGE_RE = re.compile(r"^!\[([^\]]*)\]\(images/examples/([A-Za-z0-9._-]+)\.png\)\s*$")


@dataclass
class Example:
    name: str
    alt: str
    markdown: str
    source: str


def find_examples() -> list[Example]:
    examples: list[Example] = []
    seen: dict[str, str] = {}
    for path in DOC_FILES:
        lines = path.read_text(encoding="utf-8").splitlines()
        i = 0
        while i < len(lines):
            opening = WRAPPER_OPEN_RE.match(lines[i])
            if not opening:
                i += 1
                continue
            closing = opening.group(1)
            j = i + 1
            while j < len(lines) and lines[j].strip() != closing:
                j += 1
            if j >= len(lines):
                raise SystemExit(f"{path}: unclosed {closing} block at line {i + 1}")
            body = lines[i + 1 : j]
            if not any(FENCE_RE.match(line) for line in body):
                i = j + 1
                continue
            k = j + 1
            if k < len(lines) and lines[k].strip() == "":
                k += 1
            image = IMAGE_RE.match(lines[k]) if k < len(lines) else None
            if not image:
                i = j + 1
                continue
            alt, name = image.group(1), image.group(2)
            if name in seen:
                raise SystemExit(
                    f"{path}:{k + 1}: image name {name!r} is also used at {seen[name]}"
                )
            seen[name] = f"{path.relative_to(REPO)}:{k + 1}"
            examples.append(
                Example(
                    name=name,
                    alt=alt,
                    markdown="\n".join(body).strip("\n") + "\n",
                    source=f"{path.relative_to(REPO)}:{i + 1}",
                )
            )
            i = j + 1
    return examples


PROFILE = """version = "2"

[document]
confidential = ""
watermark = ""

[theme]
id = "@puzzle/blueprint"

[theme.heading]
style = "plain"

[toc]
enabled = false
"""


def prepare_workspace(work: Path, examples: list[Example]) -> None:
    shutil.copytree(FIXTURE, work, dirs_exist_ok=True)
    (work / "config" / "build-profile.toml").write_text(PROFILE, encoding="utf-8")

    targets = (work / "build-targets.toml").read_text(encoding="utf-8").rstrip() + "\n"
    for example in examples:
        target = target_id(example.name)
        root = f"examples/{example.name}"
        doc_dir = work / root / "src"
        doc_dir.mkdir(parents=True, exist_ok=True)
        (doc_dir / "index.md").write_text(
            f"# {example.alt}\n\n## {example_heading(example)}\n\n{example.markdown}",
            encoding="utf-8",
        )
        if EXAMPLES_SUPPORT.is_dir():
            shutil.copytree(EXAMPLES_SUPPORT, doc_dir, dirs_exist_ok=True)
        targets += f'\n[[targets]]\nid = "{target}"\nroot = "{root}"\n'
    (work / "build-targets.toml").write_text(targets, encoding="utf-8")


def target_id(name: str) -> str:
    return f"example-{name}"


def example_heading(example: Example) -> str:
    return f"Example {example.name}"


def heading_bottom_points(pdf: Path, heading: str) -> dict[int, float]:
    """Bottom y (in points) of the chapter heading on each page that has it."""
    result = subprocess.run(
        ["pdftotext", "-bbox-layout", str(pdf), "-"],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        raise SystemExit(f"pdftotext failed for {pdf}: {result.stderr.strip()}")
    root = ET.fromstring(result.stdout)
    wanted = heading.split()
    bottoms: dict[int, float] = {}
    page_index = 0
    for page in root.iter():
        if page.tag.rsplit("}", 1)[-1] != "page":
            continue
        page_index += 1
        for line in page.iter():
            if line.tag.rsplit("}", 1)[-1] != "line":
                continue
            words = [
                (word.text or "")
                for word in line
                if word.tag.rsplit("}", 1)[-1] == "word"
            ]
            if all(token in words for token in wanted):
                bottoms[page_index] = max(bottoms.get(page_index, 0.0), float(line.attrib["yMax"]))
    if not bottoms:
        raise SystemExit(f"{pdf}: heading {heading!r} was not found by pdftotext")
    return bottoms


def build_pdf(work: Path) -> None:
    env = os.environ.copy()
    env.setdefault("CARGO_TARGET_DIR", str(REPO / "target"))
    cmd = [
        "cargo",
        "run",
        "--release",
        "-p",
        "puzzle-cli",
        "--",
        "--cwd",
        str(work),
        "build",
        "--format",
        "pdf",
    ]
    result = subprocess.run(cmd, cwd=REPO, env=env, capture_output=True, text=True)
    if result.returncode != 0:
        if result.stdout:
            sys.stderr.write(result.stdout)
        if result.stderr:
            sys.stderr.write(result.stderr)
        raise SystemExit(f"puzzle build failed with exit code {result.returncode}")
    if result.stderr.strip():
        sys.stderr.write(result.stderr)


def trim_page(page: Image.Image, skip_top_px: int = 0) -> Image.Image | None:
    width, height = page.size
    x0 = round(MARGIN_LEFT_MM / PAGE_WIDTH_MM * width)
    x1 = round((PAGE_WIDTH_MM - MARGIN_RIGHT_MM) / PAGE_WIDTH_MM * width)
    y0 = round(MARGIN_TOP_MM / PAGE_HEIGHT_MM * height)
    y1 = round((PAGE_HEIGHT_MM - MARGIN_BOTTOM_MM) / PAGE_HEIGHT_MM * height)
    y0 = min(y1, max(y0, skip_top_px))
    body = page.crop((x0, y0, x1, y1)).convert("RGB")

    # Trim near-white margins inside the body area.
    gray = ImageOps.grayscale(body)
    mask = gray.point(lambda value: 255 if value < 250 else 0)
    bbox = mask.getbbox()
    if bbox is None:
        return None
    left, top, right, bottom = bbox
    width, height = body.size
    left = max(0, left - PAD)
    top = max(0, top - PAD)
    right = min(width, right + PAD)
    bottom = min(height, bottom + PAD)
    return body.crop((left, top, right, bottom))


def render(work: Path, example: Example, out_path: Path) -> tuple[int, int]:
    target = target_id(example.name)
    pdf = work / "dist" / target / f"{target}.pdf"
    if not pdf.is_file():
        raise SystemExit(f"{pdf}: PDF was not written")
    with tempfile.TemporaryDirectory(prefix=f"doc-images-{example.name}-") as tmp:
        prefix = Path(tmp) / "page"
        result = subprocess.run(
            ["pdftoppm", "-r", str(DPI), "-png", "-f", "2", str(pdf), str(prefix)],
            capture_output=True,
            text=True,
        )
        if result.returncode != 0:
            raise SystemExit(
                f"pdftoppm failed for {pdf}: {result.stderr.strip()}"
            )
        pages = sorted(
            Path(tmp).glob("page-*.png"),
            key=lambda p: int(p.stem.rsplit("-", 1)[1]),
        )
        if not pages:
            raise SystemExit(f"{pdf}: no page after the cover")

        heading_bottoms = heading_bottom_points(pdf, example_heading(example))
        crops: list[Image.Image] = []
        for number, page in enumerate(pages, start=2):
            skip_top = 0
            if number in heading_bottoms:
                # pdftotext gives points on the page; the image is at DPI.
                skip_top = (
                    math.ceil(heading_bottoms[number] * DPI / 72.0) + 4
                )
            with Image.open(page) as opened:
                crop = trim_page(opened.convert("RGB"), skip_top)
            if crop is not None:
                crops.append(crop)
        if not crops:
            raise SystemExit(f"{pdf}: no drawable content")
        if len(crops) == 1:
            image = crops[0]
        else:
            width = max(crop.width for crop in crops)
            height = sum(crop.height for crop in crops) + PAGE_GAP * (len(crops) - 1)
            image = Image.new("RGB", (width, height), "white")
            y = 0
            for crop in crops:
                image.paste(crop, (0, y))
                y += crop.height + PAGE_GAP

        out_path.parent.mkdir(parents=True, exist_ok=True)
        image.save(out_path, optimize=True)
        return image.size


def main() -> int:
    examples = find_examples()
    if not examples:
        raise SystemExit("no examples found")
    print(f"found {len(examples)} examples")
    with tempfile.TemporaryDirectory(prefix="puzzle-doc-images-") as tmp:
        work = Path(tmp)
        prepare_workspace(work, examples)
        print("building PDFs...")
        build_pdf(work)
        for example in examples:
            out = OUT_DIR / f"{example.name}.png"
            width, height = render(work, example, out)
            size = out.stat().st_size
            print(
                f"wrote {out.relative_to(REPO)} "
                f"({width}x{height}, {size} bytes) from {example.source}"
            )
    return 0


if __name__ == "__main__":
    sys.exit(main())
