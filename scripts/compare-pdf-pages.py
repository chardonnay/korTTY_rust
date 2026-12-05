"""Compare every rendered page of the Java and Rust PDF preview fixtures."""
import argparse
import hashlib
import json
import subprocess
import tempfile
import unicodedata
from io import BytesIO
from pathlib import Path

import numpy as np
import pdfplumber
from PIL import Image
from pypdf import PdfReader, PdfWriter, Transformation
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen.canvas import Canvas

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("java", type=Path)
parser.add_argument("rust", type=Path)
parser.add_argument("results", type=Path)
parser.add_argument("--comparison", type=Path, help="write searchable side-by-side pages")
parser.add_argument("--include-batches", action="store_true",
                    help="include long reports, alternate layouts and combined PDFs")
parser.add_argument("--max-visible-difference", type=float, metavar="PERCENT",
                    help="fail if any page exceeds this percentage of pixels with an RGB-channel difference above 16")
args = parser.parse_args()
families = ["chat-report", "chat-compact", "journal", "swarm", "map", "activity",
            "analysis", "analysis-post"]
if args.include_batches:
    families.extend(["chat-report-multi", "chat-compact-multi", "journal-multi", "map-portrait", "swarm-compact", "activity-combined", "combined", "combined-index",
                     "diagram-wide", "diagram-tall", "combined-diagrams"])
report = {"dpi": 120, "reports": {}}
titles = {
    "chat-report": "AI chat report", "chat-compact": "Compact AI chat",
    "journal": "Session journal", "swarm": "Swarm report", "map": "Connection map",
    "activity": "Agent activity", "analysis": "Code analysis before applying",
    "analysis-post": "Code analysis after applying", "chat-report-multi": "Long AI chat report",
    "chat-compact-multi": "Long compact AI chat", "journal-multi": "Multi-page session journal",
    "map-portrait": "Portrait connection map", "swarm-compact": "Compact Swarm report",
    "activity-combined": "Four Agent runs", "combined": "Combined analysis reports",
    "combined-index": "Combined analysis with a two-page index",
    "diagram-wide": "Analysis with a landscape flow diagram",
    "diagram-tall": "Analysis with a five-part flow diagram",
    "combined-diagrams": "Combined analysis with wide and tall diagrams",
}
if args.comparison:
    font_file = Path(__file__).resolve().parents[1] / "src/session_journal/export/pdf/fonts/NotoSans-Regular.ttf"
    pdfmetrics.registerFont(TTFont("ComparisonLabel", str(font_file)))
comparison = PdfWriter()
comparison.add_metadata({"/Title": "korTTY PDF comparison | Java and Rust"})
mismatch = False
page_images = {}
def navigation(document, page_count):
    """Read internal destinations, separately from any footer URI."""
    numbers = {p.indirect_reference.idnum: i+1 for i, p in enumerate(document.pages)}
    links = []
    for i, page in enumerate(document.pages[:page_count]):
        for ref in page.get("/Annots", []):
            annot = ref.get_object()
            action = annot.get("/A", {})
            if hasattr(action, "get_object"):
                action = action.get_object()
            dest = annot.get("/Dest") or action.get("/D")
            if isinstance(dest, list):
                links.append({"from": i+1, "to": numbers[dest[0].idnum],
                              "rect": [round(float(x), 2) for x in annot["/Rect"]]})
    return links

def outline(document, nodes, level=0):
    for node in nodes:
        if isinstance(node, list):
            yield from outline(document, node, level + 1)
        else:
            yield [level, node.title, document.get_destination_page_number(node) + 1]

def printed_content(path):
    with pdfplumber.open(path) as document:
        pages = []
        for page in document.pages:
            text = "".join(line["text"] for line in page.extract_text_lines(return_chars=False))
            bitmaps = [
                (tuple(image["srcsize"]), tuple(image[key] for key in ("x0", "top", "x1", "bottom")))
                for image in page.images
            ]
            pages.append(("".join(unicodedata.normalize("NFKC", text).split()), bitmaps))
        return pages


for family in families:
    paths = [args.java / ("java-" + family.removeprefix("chat-") + ".pdf"),
             args.rust / ("preview-" + family + ".pdf")]
    docs = [PdfReader(path) for path in paths]
    counts = [len(doc.pages) for doc in docs]
    content = [printed_content(path) for path in paths]
    mismatch |= counts[0] != counts[1]
    result = {"java_pages": counts[0], "rust_pages": counts[1], "pages": []}
    report["reports"][family] = result
    batch = family in ("combined", "combined-index", "combined-diagrams")
    if batch or family in ("analysis", "analysis-post", "diagram-wide", "diagram-tall"):
        targets = [
            [(link["from"], link["to"]) for link in navigation(doc, len(doc.pages))]
            for doc in docs
        ]
        result["internal_links"] = len(targets[0])
        result["matching_internal_link_pages"] = targets[0] == targets[1]
        mismatch |= targets[0] != targets[1]
        outlines = [list(outline(d, d.outline)) for d in docs]
        result["matching_outline_titles_and_pages"] = outlines[0] == outlines[1]
        mismatch |= outlines[0] != outlines[1]
    if batch:
        covers = 2 if family == "combined-index" else 1
        chapters = ("diagram-wide", "diagram-tall") if family == "combined-diagrams" else ("analysis", "analysis-post")
        expected = [covers + 1, covers + 1 + len(page_images[(chapters[0], 0)])]
        result["chapter_links"] = {}
        for j, doc in enumerate(docs):
            links = navigation(doc, covers)
            result["chapter_links"][["java", "rust"][j]] = links
            mismatch |= [link["to"] for link in links] != expected
        result["matching_chapter_link_rectangles"] = result["chapter_links"]["java"] == result["chapter_links"]["rust"]
        mismatch |= not result["matching_chapter_link_rectangles"]
    for j in range(2):
        page_images[(family, j)] = []
    for i in range(max(counts)):
        pages = [doc.pages[i] if i < len(doc.pages) else None for doc in docs]
        dims = [tuple(map(float, (p.mediabox.width, p.mediabox.height))) if p is not None else (0, 0)
                for p in pages]
        metrics = {"page": i + 1, "same_size_within_0.01pt":
                   all(abs(x-y) < 0.01 for x, y in zip(*dims))}
        mismatch |= not metrics["same_size_within_0.01pt"]
        if i < min(counts):
            (java_text, java_images), (rust_text, rust_images) = [pages[i] for pages in content]
            if "diagram" in family and (java_images or rust_images):
                metrics["matching_diagram_strip_pixels"] = [image[0] for image in java_images] == [
                    image[0] for image in rust_images
                ]
                offsets = [abs(a-b) for left, right in zip(java_images, rust_images)
                           for a,b in zip(left[1], right[1])]
                metrics["largest_image_edge_offset_pt"] = round(max(offsets, default=0), 4)
                mismatch |= not metrics["matching_diagram_strip_pixels"]
            metrics["same_normalized_printed_text"] = java_text == rust_text
            if java_text != rust_text:
                # The native demo run has no retry counter. Preserve that distinction in the measurement.
                expected_retry = rust_text.replace("RetriesnotrecordedWorkitems", "Retries0Workitems")
                metrics["only_text_difference_is_unrecorded_retry_count"] = java_text == expected_retry
                mismatch |= java_text != expected_retry
        with tempfile.TemporaryDirectory() as temp:
            images = []
            for j, path in enumerate(paths):
                if pages[j] is None:
                    continue
                prefix = Path(temp) / str(j)
                subprocess.run(["pdftoppm", "-r", "120", "-f", str(i+1), "-l", str(i+1),
                                "-singlefile", "-png", str(path), str(prefix)], check=True)
                with Image.open(prefix.with_suffix(".png")) as img:
                    rgb = img.convert("RGB")
                    images.append(np.asarray(rgb, dtype=np.int16))
                    digest = hashlib.sha256(rgb.tobytes()).hexdigest()
                    page_images[(family, j)].append(digest)
                    metrics[["java", "rust"][j] + "_raster_sha256"] = digest
                    if batch and i >= covers:
                        chapter = chapters[0]
                        index = i - covers
                        if index >= len(page_images[(chapter, j)]):
                            index -= len(page_images[(chapter, j)])
                            chapter = chapters[1]
                        same = index < len(page_images[(chapter,j)]) and digest == page_images[(chapter,j)][index]
                        metrics[["java", "rust"][j] + "_matches_standalone_chapter"] = same
                        mismatch |= not same
            if len(images) == 2 and images[0].shape == images[1].shape:
                delta = np.abs(images[0] - images[1]).max(axis=2)
                metrics["different_pixels"] = int(np.count_nonzero(delta))
                metrics["different_percent"] = round(float((delta > 0).mean()) * 100, 4)
                percentage = float((delta > 16).mean()) * 100
                metrics["percent_delta_above_16"] = round(percentage, 4)
                if args.max_visible_difference is not None and percentage > args.max_visible_difference:
                    mismatch = True
            else:
                mismatch = True
        result["pages"].append(metrics)
        if args.comparison:
            w, h = map(max, zip(*dims))
            labels = BytesIO()
            canvas = Canvas(labels, pagesize=(2*w, h+22), initialFontName="ComparisonLabel")
            canvas.setFont("ComparisonLabel", 10)
            for j, label in enumerate(("Java", "Rust")):
                canvas.drawString(j*w+12, h+7, f"{label}  |  {titles[family]}  |  Page {i + 1} of {counts[j]}")
            canvas.showPage()
            canvas.save()
            sheet = comparison.add_page(PdfReader(labels).pages[0])
            if i == 0:
                comparison.add_outline_item(titles[family], len(comparison.pages) - 1)
            for j, page in enumerate(pages):
                if page is not None:
                    page.pop("/Annots", None)
                    sheet.merge_transformed_page(page, Transformation().translate(j*w, 0))
args.results.write_text(json.dumps(report, indent=2) + "\n")
if args.comparison:
    comparison.write(args.comparison)
if mismatch:
    raise SystemExit("A page comparison failed. Inspect the per-page results.")
