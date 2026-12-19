#!/usr/bin/env python3
"""Download every platform's OpenAPI spec from fetchlayer.dev into spec/.

The platform list comes from the documentation index, so a new platform shows
up here first (the generator then asks for its display name).
Standard library only.
"""
import json
import re
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SPEC_DIR = ROOT / "spec"
BASE = "https://fetchlayer.dev/documentation"
NOT_PLATFORMS = {"getting-started", "integrations"}


def get(url: str) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": "fetchlayer-rust-codegen"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return r.read()


def main() -> int:
    index = get(BASE).decode()
    slugs = sorted(set(re.findall(r'href="/documentation/([a-z0-9-]+)"', index)) - NOT_PLATFORMS)
    SPEC_DIR.mkdir(exist_ok=True)
    ok = 0
    for slug in slugs:
        try:
            raw = get(f"{BASE}/{slug}/openapi.json")
            spec = json.loads(raw)
        except Exception as e:  # noqa: BLE001
            print(f"skip {slug}: {e}", file=sys.stderr)
            continue
        if "paths" not in spec:
            continue
        (SPEC_DIR / f"{slug}.json").write_text(json.dumps(spec, ensure_ascii=False, indent=1, sort_keys=False) + "\n")
        ok += 1
    print(f"fetched {ok} specs into {SPEC_DIR}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
