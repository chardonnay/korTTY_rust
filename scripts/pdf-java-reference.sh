#!/usr/bin/env bash
# Run with scripts/with-scratch.sh on the reference desktop. Supply the built Java checkout,
# a JDK with the matching release, and the XML written by the Rust journal preview fixture.
set -euo pipefail
ref="${KORTTY_JAVA_REFERENCE:?Set KORTTY_JAVA_REFERENCE to the built Java checkout}"
dest="$PWD/target/verification/pdf-pages/java"
jarpath="$ref/build/classes/java/main:$ref/build/resources/main:$ref/build/jpackage-input/libs/*"
jdk="${JAVA_HOME:?Set JAVA_HOME to the reference JDK}"
mkdir -p "$dest"
repo="$PWD"
cd "$TMPDIR"
"${KORTTY_PDF_PYTHON:-python3}" - "$repo/output/pdf/preview-map.pdf" <<'PY'
from pypdf import PdfReader
import sys
icons=[i.image for i in PdfReader(sys.argv[1]).pages[0].images]
for img in icons:
 if img.width == img.height:
  img.save("router.png" if img.getpixel((64,64))[:3] == (24,112,205) else "windows.png")
PY
mkdir classes user proofs
"$jdk/bin/javac" -proc:none -cp "$jarpath" -d classes "$ref/src/main/java/de/kortty/core/"{SnippetAnalysisPdfWriter,PdfReportKit,AiChatExportService,SnippetAnalysisBatchExport,TerminalAgentActivityExportService,SessionJournalExportService}.java "$ref/src/main/java/de/kortty/ui/"{ConnectionMapPdfWriter,ConnectionMapLayout}.java "$repo/scripts/pdf-reference/ReportSamples.java" "$repo/scripts/pdf-reference/MapSamples.java"
"$jdk/bin/java" -Djava.awt.headless=true -Duser.home="$TMPDIR/user" -Duser.timezone=UTC -cp "classes:$jarpath" de.kortty.core.ReportSamples "$TMPDIR/proofs" "$repo/target/verification/pdf-pages" > "$TMPDIR/run.log" 2>&1 || { tail -30 "$TMPDIR/run.log"; exit 1; }
"$jdk/bin/java" -Djava.awt.headless=true -Duser.home="$TMPDIR/user" -cp "classes:$jarpath" de.kortty.ui.MapSamples "$TMPDIR/proofs" > "$TMPDIR/map.log" 2>&1 || { tail -30 "$TMPDIR/map.log"; exit 1; }
cp proofs/*.pdf "$dest/"
