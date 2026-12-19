#!/usr/bin/env python3
"""Check the generated types against LIVE API responses.

    FETCHLAYER_API_KEY=... python3 codegen/live_check.py fetch [platform ...]
    python3 codegen/live_check.py check [platform ...]

``fetch`` calls each endpoint once with the request example from its spec
(``maxItems`` dropped, multi-answer counts cut to 1, so it bills about one
credit per endpoint) and saves the JSON body to ``live-samples/`` (gitignored;
never commit it). ``check`` compares every saved body with the response schema
(after ``codegen/overrides.json``) and lists fields the schema lacks and
values whose JSON type differs from the schema. ``cargo test --test live_samples``
then requires each sample to deserialize without losing data.

The API key is read from the environment and is never written anywhere.
"""
from __future__ import annotations

import concurrent.futures as cf
import json
import os
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import generate  # noqa: E402

ROOT = generate.ROOT
SAMPLES = ROOT / "live-samples"
BASE = os.environ.get("FETCHLAYER_BASE_URL", "https://api.fetchlayer.dev/").rstrip("/") + "/"
CHEAPEN = {"maxItems": None, "runs": 1, "maxPrompts": 1, "includeSuggestedPrompts": False}


def load_index():
    return json.loads(generate.INDEX_FILE.read_text())


def call(ep: dict, key: str) -> dict:
    body = dict(ep["requestExample"] or {})
    for k, v in CHEAPEN.items():
        if k in body:
            if v is None:
                body.pop(k)
            else:
                body[k] = v
    if ep["timeoutMs"]:
        body.setdefault("timeoutMs", 60000)
    data = json.dumps(body).encode()
    req = urllib.request.Request(
        BASE + ep["path"].lstrip("/"),
        data=data,
        method="POST",
        headers={"Authorization": f"Bearer {key}", "Content-Type": "application/json", "User-Agent": "fetchlayer-rust-live-check"},
    )
    t0 = time.time()
    try:
        with urllib.request.urlopen(req, timeout=260) as r:
            status, raw, rid = r.status, r.read(), r.headers.get("x-request-id")
    except urllib.error.HTTPError as e:
        status, raw, rid = e.code, e.read(), e.headers.get("x-request-id")
    except Exception as e:  # noqa: BLE001
        return {"status": 0, "error": str(e).replace(key, "<key>"), "seconds": round(time.time() - t0, 1)}
    try:
        parsed = json.loads(raw)
    except Exception:  # noqa: BLE001
        parsed = raw[:500].decode(errors="replace")
    return {"status": status, "requestId": rid, "seconds": round(time.time() - t0, 1), "request": body, "body": parsed}


def fetch(platforms: list[str]) -> None:
    key = os.environ.get("FETCHLAYER_API_KEY", "").strip()
    if not key:
        sys.exit("set FETCHLAYER_API_KEY")
    eps = [e for e in load_index() if e["method"] == "POST" and (not platforms or e["platform"] in platforms)]
    eps = [e for e in eps if e["requestExample"] is not None]
    print(f"calling {len(eps)} endpoints once each")

    def run(ep):
        out = call(ep, key)
        d = SAMPLES / ep["module"]
        d.mkdir(parents=True, exist_ok=True)
        name = ep["rustMethod"].split(".")[-1]
        (d / f"{name}.json").write_text(json.dumps(out, ensure_ascii=False, indent=1))
        code = out.get("body", {}).get("code") if isinstance(out.get("body"), dict) else None
        return f"{out['status']:>3} {out.get('seconds')}s {ep['path']} {code or ''}"

    with cf.ThreadPoolExecutor(6) as ex:
        for line in ex.map(run, eps):
            print(line, flush=True)


# --------------------------------------------------------------------------- check

def json_type(v) -> str:
    if v is None:
        return "null"
    if isinstance(v, bool):
        return "boolean"
    if isinstance(v, int):
        return "integer"
    if isinstance(v, float):
        return "integer" if v.is_integer() else "number"
    if isinstance(v, str):
        return "string"
    if isinstance(v, list):
        return "array"
    return "object"


def infer_schema(v) -> dict:
    """A schema for a value seen live. Numbers become "number" (f64) so a later
    fractional value never fails; nulls give no type (kept as raw JSON)."""
    jt = json_type(v)
    if jt == "null":
        return {"description": "Seen live, not yet in the API docs; kept as raw JSON."}
    if jt == "object":
        return {"type": ["object", "null"], "properties": {k: infer_schema(x) for k, x in v.items()},
                "description": "Seen live, not yet in the API docs."}
    if jt == "array":
        items = [infer_schema(x) for x in v if x is not None]
        item = items[0] if items and all(json.dumps(i, sort_keys=True) == json.dumps(items[0], sort_keys=True) for i in items) else {}
        if items and all(i.get("type") == ["object", "null"] for i in items):
            props = {}
            for x in v:
                if isinstance(x, dict):
                    for k, val in x.items():
                        if k not in props or "type" not in props[k]:
                            props[k] = infer_schema(val)
            item = {"type": "object", "properties": props}
        return {"type": ["array", "null"], "items": item, "description": "Seen live, not yet in the API docs."}
    t = "number" if jt in ("integer", "number") else jt
    return {"type": [t, "null"], "description": "Seen live, not yet in the API docs."}


def check_value(v, schema, resolver, path, loc, out):
    """loc = (component or None, [pointer parts]) of `schema`."""
    if not isinstance(schema, dict):
        return
    if "$ref" in schema:
        name = schema["$ref"].rsplit("/", 1)[-1]
        loc = (name, [])
    schema, _ = resolver.deref(schema)
    types = generate.types_of(schema)
    jt = json_type(v)
    if types and jt != "null":
        ok = jt in types or (jt == "integer" and "number" in types)
        if not ok:
            out.append(("type", path, f"schema {types}, live {jt}: {json.dumps(v, ensure_ascii=False)[:60]}", loc,
                        {"value": v, "schema": schema}))
            return
    if jt == "object" and isinstance(schema.get("properties"), dict):
        props = schema["properties"]
        for k, sub in v.items():
            if k in props:
                check_value(sub, props[k], resolver, f"{path}.{k}", (loc[0], loc[1] + ["properties", k]), out)
            else:
                out.append(("extra", f"{path}.{k}", json_type(sub), (loc[0], loc[1] + ["properties", k]), sub))
    if jt == "array" and isinstance(schema.get("items"), dict):
        for item in v[:50]:
            check_value(item, schema["items"], resolver, f"{path}[]", (loc[0], loc[1] + ["items"]), out)


def samples(platforms):
    """Live samples, then the spec's own response examples (which also catch
    schema/example disagreements in the docs)."""
    for ep in load_index():
        if platforms and ep["platform"] not in platforms:
            continue
        name = ep["rustMethod"].split(".")[-1]
        f = SAMPLES / ep["module"] / f"{name}.json"
        if f.exists():
            yield ep, json.loads(f.read_text())
        f = generate.FIXTURE_DIR / ep["module"] / f"{name}.json"
        if f.exists():
            yield ep, {"status": 200, "body": json.loads(f.read_text()), "example": True}


def findings(platforms, verbose=True):
    overrides = generate.load_overrides()
    specs = {}
    total = {"type": 0, "extra": 0}
    found = []
    for ep, sample in samples(platforms):
        if sample.get("status") != 200:
            body = sample.get("body")
            code = body.get("code") if isinstance(body, dict) else body
            if verbose:
                print(f"-- {ep['path']}: status {sample.get('status')} {code} {sample.get('error', '')}")
            continue
        slug = ep["platform"]
        if slug not in specs:
            spec = json.loads((generate.SPEC_DIR / f"{slug}.json").read_text())
            generate.apply_overrides(slug, spec, overrides)
            specs[slug] = spec
        spec = specs[slug]
        resolver = generate.Resolver(spec)
        op_path = ep["specPath"]
        op = next(iter(spec["paths"][op_path].values()))
        schema = op["responses"]["200"]["content"]["application/json"]["schema"]
        out = []
        check_value(sample["body"], schema, resolver, "$", (None, []), out)
        seen = set()
        for o in out:
            if o[:2] in seen:
                continue
            seen.add(o[:2])
            total[o[0]] += 1
            found.append((slug, op_path, o))
            if verbose:
                print(f"{o[0]:5} {ep['path']} {o[1]} {o[2]}")
    print(f"total: {total}")
    return found


def check(platforms):
    findings(platforms)


def infer(platforms):
    """Write overrides for every finding (extras typed from the live value; type
    mismatches widened to raw JSON)."""
    found = findings(platforms, verbose=False)
    ov = generate.load_overrides()
    def key(e):
        return (e.get("component"), e.get("path"), e.get("pointer"))
    for slug, op_path, (kind, path, info, loc, val) in found:
        comp, parts = loc
        entry = {"pointer": "/" + "/".join(p.replace("~", "~0").replace("/", "~1") for p in parts)}
        if comp:
            entry["component"] = comp
        else:
            entry["path"] = op_path
        lst = ov.setdefault(slug, [])
        if any(key(e) == key(entry) for e in lst):
            continue
        if kind == "extra":
            entry["set"] = infer_schema(val)
            entry["why"] = "field returned live, missing from the spec"
        else:
            new = infer_schema(val["value"])
            old_desc = val["schema"].get("description")
            if old_desc:
                new["description"] = old_desc
            entry["set"] = new
            entry["why"] = f"live type differs from spec: {info}"
        lst.append(entry)
    for slug in ov:
        ov[slug].sort(key=lambda e: (e.get("component") or "", e.get("path") or "", e.get("pointer")))
    generate.OVERRIDES.write_text(json.dumps(dict(sorted(ov.items())), ensure_ascii=False, indent=1) + "\n")
    print(f"wrote {generate.OVERRIDES}")


if __name__ == "__main__":
    cmds = {"fetch": fetch, "check": check, "infer": infer}
    if len(sys.argv) < 2 or sys.argv[1] not in cmds:
        sys.exit(__doc__)
    cmds[sys.argv[1]](sys.argv[2:])
