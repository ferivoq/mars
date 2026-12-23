#!/usr/bin/env python3
import re
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
NAME = "GeistMonoNerdFontPropo-Regular.otf"
SOURCE = Path(sys.argv[1] if len(sys.argv) > 1 else f"/usr/share/fonts/OTF/{NAME}")
TARGET = HERE / "fonts" / NAME
SCANNED = ["src/mars-shell/ui/qml", "src/mars-shell/ui/src", "src/mars-shell/core", "www/tools/web-mars/page"]
SUFFIXES = {".qml", ".js", ".mjs", ".cpp", ".h", ".rs", ".json", ".toml", ".html"}
ESCAPE = re.compile(r"\\u\{([0-9A-Fa-f]{4,6})\}|\\u([0-9A-Fa-f]{4})")


def codepoints(text):
    escaped = (int(a or b, 16) for a, b in ESCAPE.findall(text))
    return {c for c in (*map(ord, text), *escaped) if 0xE000 <= c <= 0xF8FF or 0xF0000 <= c <= 0xFFFFD}


wanted = set(TTFont(TARGET).getBestCmap())
for folder in SCANNED:
    for path in (REPO / folder).rglob("*"):
        if path.suffix in SUFFIXES and path.is_file() and "target" not in path.parts:
            wanted |= codepoints(path.read_text(errors="ignore"))

font = TTFont(SOURCE)
have = wanted & set(font.getBestCmap())
before = len(TTFont(TARGET).getBestCmap())
options = subset.Options()
options.name_IDs = ["*"]
options.layout_features = ["*"]
subsetter = subset.Subsetter(options)
subsetter.populate(unicodes=have)
subsetter.subset(font)
font.save(TARGET)
print(f"{before} -> {len(have)} glyphs, {TARGET.stat().st_size} bytes")
