#!/usr/bin/env python3
"""Copy the texts the screens need from RiceCallStaticJson into assets/locales.

Usage: python3 tools/copy_locales.py ../RiceCallStaticJson/docs/locales
"""
import json
import pathlib
import shutil
import sys

# The App has no Japanese in its menu.
LEFT_OUT = ["ja-JP"]
FILES = ["app", "message", "system", "badge", "country", "position", "rpc"]
target = pathlib.Path(__file__).resolve().parent.parent / "assets/locales"

shutil.rmtree(target, ignore_errors=True)
for folder in sorted(path for path in pathlib.Path(sys.argv[1]).iterdir() if path.is_dir() and path.name not in LEFT_OUT):
    (target / folder.name).mkdir(parents=True)
    for name in FILES:
        texts = json.loads((folder / f"{name}.json").read_text(encoding="utf-8"))
        (target / folder.name / f"{name}.json").write_text(json.dumps(texts, ensure_ascii=False, indent=0) + "\n", encoding="utf-8")
