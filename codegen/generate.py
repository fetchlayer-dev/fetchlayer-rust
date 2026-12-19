#!/usr/bin/env python3
"""FetchLayer Rust SDK generator.

Reads the per-platform OpenAPI specs in ``spec/*.json`` (fetched with
``codegen/fetch_specs.py``), applies ``codegen/overrides.json`` (corrections
found by verifying against live responses), and writes:

  * ``src/generated/<platform>.rs``   typed requests, responses and API methods
  * ``src/generated/mod.rs``          module list and ``Client`` accessors
  * ``tests/spec_examples.rs``        one test per documented response example
  * ``codegen/endpoints.json``        endpoint index (used by README/llms.txt tooling)
  * the ``[features]`` block of ``Cargo.toml`` between the generator markers

Pure Python 3 standard library, deterministic output. Re-run it whenever the
API changes:

    python3 codegen/fetch_specs.py && python3 codegen/generate.py && cargo fmt
"""
from __future__ import annotations

import copy
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SPEC_DIR = ROOT / "spec"
OUT_DIR = ROOT / "src" / "generated"
TEST_FILE = ROOT / "tests" / "spec_examples.rs"
FIXTURE_DIR = ROOT / "tests" / "fixtures" / "spec"
OVERRIDES = ROOT / "codegen" / "overrides.json"
INDEX_FILE = ROOT / "codegen" / "endpoints.json"
DOCS = "https://fetchlayer.dev/documentation"

# Human-facing platform names, in README order. The key is the spec slug.
PLATFORMS: dict[str, str] = {
    "reddit": "Reddit",
    "twitter": "X / Twitter",
    "tiktok": "TikTok",
    "instagram": "Instagram",
    "youtube": "YouTube",
    "threads": "Threads",
    "bluesky": "Bluesky",
    "weibo": "Weibo",
    "douyin": "Douyin",
    "link-in-bio": "Link in Bio",
    "appstore": "Apple App Store",
    "playstore": "Google Play Store",
    "facebook-ad-library": "Facebook Ad Library",
    "google-ad-library": "Google Ad Library",
    "linkedin-ad-library": "LinkedIn Ad Library",
    "tiktok-ad-library": "TikTok Ad Library",
    "trustpilot": "Trustpilot",
    "tripadvisor": "Tripadvisor",
    "glassdoor": "Glassdoor",
    "goodreads": "Goodreads",
    "producthunt": "Product Hunt",
    "google-maps": "Google Maps",
    "shopify-stores": "Shopify stores",
    "woocommerce-stores": "WooCommerce stores",
    "amazon": "Amazon",
    "ebay": "eBay",
    "aliexpress": "AliExpress",
    "temu": "Temu",
    "facebook-marketplace": "Facebook Marketplace",
    "airbnb": "Airbnb",
    "booking": "Booking.com",
    "flights": "Flights",
    "upwork": "Upwork",
    "makerworld": "MakerWorld",
    "printables": "Printables",
    "google-search": "Google Search",
    "bing": "Bing",
    "duckduckgo": "DuckDuckGo",
    "chatgpt": "ChatGPT (AI visibility)",
    "email-finder": "Email Finder",
    "web-unblocker": "Web Unblocker",
    "fetchlayer": "Account",
}

# Docs pages whose slug is not the path (checked against the live docs index).
DOC_SLUG_OVERRIDES = {
    ("fetchlayer", "/me/credits"): "me-credits",
    ("youtube", "/comments/replies"): "replies",
}

# Lists that are metadata, never the page's items.
NOT_ITEMS = {"warnings", "missing", "notes", "errors", "skipped", "skippedAds", "failures", "excluded"}

# Paths the spec gets wrong, verified live (spec path -> real path).
PATH_OVERRIDES = {
    ("youtube", "/comments/replies"): "/replies",  # spec path answers 404 "Unknown endpoint"
}

# Spec response examples that contradict live responses (live wins; reported upstream).
KNOWN_BAD_EXAMPLES = {
    ("youtube", "replies"): "example has comment as a string; live responses send an object",
}

# Responses with more than one top-level list: the list `.items()` streams.
PRIMARY_ITEMS: dict[tuple[str, str], str] = {
    ("twitter", "search"): "tweets",
}

RUST_KEYWORDS = {
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for",
    "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
    "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where",
    "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "gen",
}
RESERVED_TYPES = {
    "Option", "Result", "Vec", "String", "Box", "Value", "Map", "Self", "Client", "Error",
    "Media", "Pages", "Some", "None", "Ok", "Err", "Default", "Serialize", "Deserialize",
    "Clone", "Debug", "Bytes",
}


# --------------------------------------------------------------------------- naming

def words(s: str) -> list[str]:
    s = re.sub(r"([a-z0-9])([A-Z])", r"\1 \2", s)
    s = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1 \2", s)
    return [w for w in re.split(r"[^A-Za-z0-9]+", s) if w]


def snake(s: str) -> str:
    out = "_".join(w.lower() for w in words(s)) or "field"
    if out[0].isdigit():
        out = "n" + out
    if out in RUST_KEYWORDS:
        out += "_"
    return out


def pascal(s: str) -> str:
    out = "".join(w[:1].upper() + w[1:] for w in words(s)) or "Item"
    if out[0].isdigit():
        out = "N" + out
    return out


def singular(s: str) -> str:
    if s.endswith("ies") and len(s) > 4:
        return s[:-3] + "y"
    for suf in ("sses", "shes", "ches", "xes"):
        if s.endswith(suf):
            return s[:-2]
    if s.endswith("s") and not s.endswith("ss") and len(s) > 3:
        return s[:-1]
    return s


def doc_lines(text: str | None, indent: str, prefix: str = "///") -> list[str]:
    if not text:
        return []
    text = text.replace("```", "`").replace("\r", "")
    out = []
    for para in text.split("\n"):
        para = para.strip()
        out.append(f"{indent}{prefix} {para}".rstrip())
    return out


def rust_str(s: str) -> str:
    return json.dumps(s, ensure_ascii=False)


# --------------------------------------------------------------------------- schema helpers

def types_of(schema: dict) -> list[str]:
    t = schema.get("type")
    if t is None:
        if "properties" in schema:
            return ["object"]
        if "items" in schema:
            return ["array"]
        return []
    return [t] if isinstance(t, str) else list(t)


def non_null(schema: dict) -> list[str]:
    return [t for t in types_of(schema) if t != "null"]


class Resolver:
    def __init__(self, spec: dict):
        self.components = spec.get("components", {}).get("schemas", {})

    def deref(self, schema: dict) -> tuple[dict, str | None]:
        ref = schema.get("$ref")
        if not ref:
            return schema, None
        name = ref.rsplit("/", 1)[-1]
        target = self.components[name]
        merged = dict(target)
        if "description" in schema:
            merged.setdefault("description", schema["description"])
        return merged, name


def shape_key(schema: dict, resolver: Resolver) -> str:
    """Structure of a schema, ignoring descriptions/examples, for de-duplication."""

    def strip(s, depth=0):
        if depth > 40:
            return "deep"
        if isinstance(s, dict):
            if "$ref" in s:
                s, _ = resolver.deref(s)
            return {
                k: strip(v, depth + 1)
                for k, v in sorted(s.items())
                if k not in ("description", "example", "examples", "title", "format", "enum", "default")
            }
        if isinstance(s, list):
            return [strip(v, depth + 1) for v in s]
        return s

    return hashlib.sha1(json.dumps(strip(schema), sort_keys=True).encode()).hexdigest()


# --------------------------------------------------------------------------- model

class Field:
    def __init__(self, json_name, rust_name, rust_type, kind, doc, required=False):
        self.json_name = json_name
        self.rust_name = rust_name
        self.rust_type = rust_type  # inner type (without Option/Vec wrapping for kind opt)
        self.kind = kind  # "opt" | "vec" | "value"
        self.doc = doc
        self.required = required


class Struct:
    def __init__(self, name, doc, fields):
        self.name = name
        self.doc = doc
        self.fields = fields


class ModuleGen:
    """Builds the response type graph for one platform."""

    def __init__(self, slug: str, spec: dict):
        self.slug = slug
        self.spec = spec
        self.resolver = Resolver(spec)
        self.structs: dict[str, Struct] = {}
        self.order: list[str] = []
        self.by_shape: dict[str, str] = {}
        self.taken: set[str] = set()

    def reserve(self, name: str) -> None:
        self.taken.add(name)

    def unique(self, name: str, parent: str) -> str:
        if name in RESERVED_TYPES or name in self.taken:
            name = parent + name
        base, i = name, 2
        while name in self.taken or name in RESERVED_TYPES:
            name = f"{base}{i}"
            i += 1
        self.taken.add(name)
        return name

    # Response side --------------------------------------------------------
    def object_struct(self, schema: dict, hint: str, parent: str, top_name: str | None = None) -> str:
        schema, ref_name = self.resolver.deref(schema)
        key = shape_key(schema, self.resolver)
        if top_name is None and key in self.by_shape:
            return self.by_shape[key]
        if top_name:
            name = top_name
            self.taken.add(name)
        else:
            name = self.unique(pascal(ref_name) if ref_name else hint, parent)
            self.by_shape[key] = name
        self.structs[name] = Struct(name, schema.get("description"), [])  # placeholder for recursion
        self.order.append(name)
        fields = []
        used = set()
        for jname, fs in (schema.get("properties") or {}).items():
            rname = snake(jname)
            if rname in ("extra",):
                rname += "_"
            while rname in used:
                rname += "_"
            used.add(rname)
            rtype, kind = self.field_type(fs, jname, name)
            fs_d, _ = self.resolver.deref(fs) if isinstance(fs, dict) else (fs, None)
            fields.append(Field(jname, rname, rtype, kind, fs_d.get("description") if isinstance(fs_d, dict) else None))
        self.structs[name].fields = fields
        return name

    def field_type(self, fs: dict, jname: str, parent: str) -> tuple[str, str]:
        if not isinstance(fs, dict):
            return "serde_json::Value", "value"
        fs, ref_name = self.resolver.deref(fs)
        nn = non_null(fs)
        if ref_name and ("properties" in fs):
            return self.object_struct({"$ref": f"#/components/schemas/{ref_name}"}, pascal(ref_name), parent), "opt"
        if len(nn) != 1:
            return "serde_json::Value", "value"
        t = nn[0]
        if t == "string":
            return "String", "opt"
        if t == "integer":
            return "i64", "opt"
        if t == "number":
            return "f64", "opt"
        if t == "boolean":
            return "bool", "opt"
        if t == "object":
            if fs.get("properties"):
                return self.object_struct(fs, pascal(jname), parent), "opt"
            return "serde_json::Value", "value"
        if t == "array":
            items = fs.get("items") or {}
            items, iref = self.resolver.deref(items) if isinstance(items, dict) else ({}, None)
            inn = non_null(items)
            nullable_items = "null" in types_of(items)
            if iref and items.get("properties"):
                inner = self.object_struct({"$ref": f"#/components/schemas/{iref}"}, pascal(iref), parent)
            elif len(inn) != 1:
                inner = "serde_json::Value"
                nullable_items = False
            else:
                it = inn[0]
                inner = {
                    "string": "String",
                    "integer": "i64",
                    "number": "f64",
                    "boolean": "bool",
                }.get(it)
                if inner is None:
                    if it == "object" and items.get("properties"):
                        inner = self.object_struct(items, pascal(singular(jname)), parent)
                    elif it == "array":
                        inner = "serde_json::Value"
                        nullable_items = False
                    else:
                        inner = "serde_json::Value"
                        nullable_items = False
            if nullable_items:
                inner = f"Option<{inner}>"
            return inner, "vec"
        return "serde_json::Value", "value"


# --------------------------------------------------------------------------- request side

class ReqField:
    def __init__(self, json_name, rust_name, rust_type, setter_kind, doc, required):
        self.json_name = json_name
        self.rust_name = rust_name
        self.rust_type = rust_type
        self.setter_kind = setter_kind  # "into_string" | "plain" | "vec_string" | "vec" | "value"
        self.doc = doc
        self.required = required


def request_field(jname: str, fs: dict, required: bool, used: set) -> ReqField:
    rname = snake(jname)
    while rname in used or rname in ("new",):
        rname += "_"
    used.add(rname)
    nn = non_null(fs)
    doc = fs.get("description") or ""
    extras = []
    if fs.get("enum"):
        extras.append("Allowed values: " + ", ".join(f"`{v}`" for v in fs["enum"] if v is not None) + ".")
    if "default" in fs:
        extras.append(f"Default: `{json.dumps(fs['default'])}`.")
    if "example" in fs:
        ex = fs["example"]
        if isinstance(ex, str) and "string" not in types_of(fs):
            # The specs put the default, as text, in `example` for non-string params.
            extras.append(f"Default: {ex}.")
        else:
            extras.append(f"Example: `{json.dumps(ex, ensure_ascii=False)}`.")
    if extras:
        doc = (doc + "\n\n" + " ".join(extras)).strip()
    if len(nn) == 1 and nn[0] in ("string", "integer", "number", "boolean"):
        t = {"string": "String", "integer": "i64", "number": "f64", "boolean": "bool"}[nn[0]]
        return ReqField(jname, rname, t, "into_string" if t == "String" else "plain", doc, required)
    if len(nn) == 1 and nn[0] == "array":
        items = fs.get("items") or {}
        inn = non_null(items)
        if len(inn) == 1 and inn[0] in ("string", "integer", "number", "boolean"):
            it = {"string": "String", "integer": "i64", "number": "f64", "boolean": "bool"}[inn[0]]
            return ReqField(jname, rname, f"Vec<{it}>", "vec_string" if it == "String" else "vec", doc, required)
        return ReqField(jname, rname, "Vec<serde_json::Value>", "vec_value", doc, required)
    return ReqField(jname, rname, "serde_json::Value", "value", doc, required)


# --------------------------------------------------------------------------- emit

class Endpoint:
    def __init__(self, **kw):
        self.__dict__.update(kw)


def load_overrides() -> dict:
    if OVERRIDES.exists():
        return json.loads(OVERRIDES.read_text())
    return {}


def apply_overrides(slug: str, spec: dict, overrides: dict) -> None:
    """Overrides: {"<slug>": [{"path": "/search", "pointer": "/properties/x", "set": {...}}]}.

    ``pointer`` is a JSON pointer inside the 200 response schema (or inside
    ``components/schemas`` when ``component`` is given). ``set`` replaces the
    node, ``merge`` shallow-merges into it.
    """
    for ov in overrides.get(slug, []):
        if "component" in ov:
            node = spec["components"]["schemas"][ov["component"]]
        else:
            op = next(iter(spec["paths"][ov["path"]].values()))
            node = op["responses"]["200"]["content"]["application/json"]["schema"]
        parts = [p.replace("~1", "/").replace("~0", "~") for p in ov.get("pointer", "").split("/") if p]
        parent, last = None, None
        for p in parts:
            parent, last = node, p
            if isinstance(node, list):
                node = node[int(p)]
            else:
                node = node.setdefault(p, {})
        if "set" in ov:
            if parent is None:
                raise SystemExit(f"override for {slug} {ov.get('path')} needs a pointer")
            parent[last] = copy.deepcopy(ov["set"])
        if "merge" in ov:
            node.update(copy.deepcopy(ov["merge"]))
        for k in ov.get("delete", []):
            node.pop(k, None)


def gen_platform(slug: str, spec: dict) -> tuple[str, list[Endpoint], list[tuple]]:
    mod = snake(slug)
    display = PLATFORMS[slug]
    api_name = pascal(slug) + "Api"
    blocking_name = pascal(slug) + "BlockingApi"
    m = ModuleGen(slug, spec)
    resolver = m.resolver
    endpoints: list[Endpoint] = []
    req_structs: list[tuple[str, str, list[ReqField], str, list]] = []
    fixtures: list[tuple] = []

    ops = []
    for path, item in spec["paths"].items():
        for method, op in item.items():
            if method not in ("get", "post", "put", "delete", "patch"):
                continue
            ops.append((path, method, op))
    # Reserve top-level names first so nested structs never take them.
    for path, method, op in ops:
        base = pascal(op["operationId"])
        m.reserve(base + "Request")
        m.reserve(base + "Response")

    method_names = set()
    for path, method, op in ops:
        op_id = op["operationId"]
        base = pascal(op_id)
        fn = snake(op_id)
        while fn in method_names:
            fn += "_"
        method_names.add(fn)
        req_name = base + "Request"
        resp_name = base + "Response"
        doc_slug = DOC_SLUG_OVERRIDES.get((slug, path), path.strip("/"))
        doc_url = f"{DOCS}/{slug}/endpoints/{doc_slug}"
        content = op["responses"]["200"].get("content", {})
        is_binary = "application/json" not in content

        # Request ---------------------------------------------------------
        fields: list[ReqField] = []
        used: set[str] = set()
        query_fields: list[ReqField] = []
        header_fields: list[tuple[str, ReqField]] = []
        req_example = None
        if "requestBody" in op:
            body = op["requestBody"]["content"]["application/json"]
            bschema, _ = resolver.deref(body["schema"])
            req_example = (body.get("examples", {}).get("default") or {}).get("value", body.get("example"))
            required = set(bschema.get("required", []))
            for jname, fs in (bschema.get("properties") or {}).items():
                fs, _ = resolver.deref(fs)
                fields.append(request_field(jname, fs, jname in required, used))
        for p in op.get("parameters", []):
            rf = request_field(p["name"], {**p.get("schema", {}), "description": p.get("description")}, bool(p.get("required")), used)
            if p["in"] == "query":
                query_fields.append(rf)
            elif p["in"] == "header":
                header_fields.append((p["name"], rf))
            fields.append(rf)
        has_timeout = any(f.json_name == "timeoutMs" for f in fields)
        cursor_f = next((f for f in fields if f.json_name == "cursor"), None) or next(
            (f for f in fields if f.json_name == "after"), None)

        # Response --------------------------------------------------------
        resp_example = None
        resp_doc = None
        if not is_binary:
            c = content["application/json"]
            rschema = c.get("schema") or {}
            rschema_d, _ = resolver.deref(rschema)
            resp_doc = rschema_d.get("description")
            m.object_struct(rschema, resp_name, "", top_name=resp_name)
            ex = c.get("examples", {}).get("default") or {}
            resp_example = ex.get("value", c.get("example"))
            props = rschema_d.get("properties") or {}
        else:
            props = {}
        next_cursor_ok = "nextCursor" in props and "string" in types_of(resolver.deref(props["nextCursor"])[0])
        paginated = bool(cursor_f and cursor_f.rust_type == "String" and next_cursor_ok)
        items_field = None
        if paginated:
            override = PRIMARY_ITEMS.get((slug, op_id))
            st = m.structs[resp_name]
            vec_fields = [f for f in st.fields if f.kind == "vec" and not f.rust_type.startswith("Option<")
                          and f.rust_type not in ("String", "i64", "f64", "bool", "serde_json::Value")]
            if override:
                items_field = next(f for f in st.fields if f.json_name == override)
            else:
                main = [f for f in vec_fields if f.json_name not in NOT_ITEMS]
                named = [f for f in main if f.json_name == "items"]
                if named:
                    items_field = named[0]
                elif len(main) == 1:
                    items_field = main[0]
        mt = re.search(r"client timeout to at least (\d+) seconds", op.get("description") or "")
        ep = Endpoint(
            min_timeout=int(mt.group(1)) if mt else None,
            slug=slug, mod=mod, path=path, method=method.upper(), op_id=op_id, fn=fn,
            req_name=req_name, resp_name=resp_name, summary=(op.get("summary") or "").strip(),
            description=(op.get("description") or "").strip(), doc_url=doc_url, binary=is_binary,
            has_timeout=has_timeout, paginated=paginated, items_field=items_field,
            has_has_more="hasMore" in props, has_partial="partial" in props,
            query_fields=query_fields, header_fields=header_fields, fields=fields,
            req_example=req_example, has_body="requestBody" in op,
        )
        ep.cursor_field = cursor_f.rust_name if paginated else None
        endpoints.append(ep)
        req_structs.append((req_name, ep))
        if resp_example is not None and not is_binary and (slug, fn) not in KNOWN_BAD_EXAMPLES:
            fixtures.append((mod, fn, resp_name, resp_example))

    # ------------------------------------------------------------------ write
    L: list[str] = []
    w = L.append
    w(f"//! {display} endpoints: typed requests, responses and calls.")
    w("//!")
    if spec["info"].get("description"):
        for line in doc_lines(spec["info"]["description"], "", "//!"):
            w(line)
        w("//!")
    w(f"//! Reach them with [`Client::{mod}`](crate::Client::{mod}). Documentation: <{DOCS}/{slug}>")
    w("//!")
    w(f"//! @generated by `codegen/generate.py` from `spec/{slug}.json`. Do not edit by hand.")
    w("")
    w("#![allow(clippy::all, rustdoc::all, unused_imports)]")
    w("")
    w("use serde::{Deserialize, Serialize};")
    w("")
    w("use crate::{Client, Result};")
    w("")

    # API struct
    w(f"/// The {display} endpoints. Get one with [`Client::{mod}`](crate::Client::{mod}).")
    w("#[derive(Clone, Copy, Debug)]")
    w(f"pub struct {api_name}<'a> {{")
    w("    pub(crate) client: &'a Client,")
    w("}")
    w("")
    w(f"impl<'a> {api_name}<'a> {{")
    for ep in endpoints:
        full_path = f"{slug}{PATH_OVERRIDES.get((slug, ep.path), ep.path)}"
        mdoc = []
        if ep.summary:
            mdoc.append(ep.summary.rstrip(".") + ".")
        if ep.description:
            mdoc.append("")
            mdoc.append(ep.description)
        mdoc.append("")
        if ep.min_timeout:
            mdoc.append("")
            mdoc.append(f"This call can take minutes: the client waits at least {ep.min_timeout} seconds for it, whatever its configured timeout.")
        mdoc.append("")
        mdoc.append(f"`{ep.method} /{full_path}` · [Documentation]({ep.doc_url})")
        if ep.req_example is not None:
            mdoc.append("")
            mdoc.append("Example request body:")
            mdoc.append("")
            mdoc.append("```json")
            mdoc.append(json.dumps(ep.req_example, ensure_ascii=False))
            mdoc.append("```")
        for line in mdoc:
            if line.startswith("```") or line.startswith("{") or line.startswith("["):
                w(f"    /// {line}".rstrip())
            else:
                L.extend(doc_lines(line, "    ") or ["    ///"])
        if ep.binary:
            w(f"    pub async fn {ep.fn}(self, req: {ep.req_name}) -> Result<crate::Media> {{")
            hdr = ep.header_fields[0][1].rust_name if ep.header_fields else None
            hexpr = f"req.{hdr}.as_deref()" if hdr else "None"
            w(f"        let range = {hexpr}.map(str::to_owned);")
            w(f"        self.client.get_media({rust_str(full_path)}, &req, range.as_deref()).await")
            w("    }")
        elif ep.method == "GET":
            w(f"    pub async fn {ep.fn}(self, req: {ep.req_name}) -> Result<{ep.resp_name}> {{")
            w(f"        self.client.get_json({rust_str(full_path)}, &req).await")
            w("    }")
        else:
            w(f"    pub async fn {ep.fn}(self, req: {ep.req_name}) -> Result<{ep.resp_name}> {{")
            mt = f"Some(std::time::Duration::from_secs({ep.min_timeout}))" if ep.min_timeout else "None"
            w(f"        self.client.post_json({rust_str(full_path)}, &req, {str(ep.has_timeout).lower()}, {mt}).await")
            w("    }")
        if ep.paginated:
            w("")
            w(f"    /// Every page of [`{ep.fn}`](Self::{ep.fn}), following `nextCursor` (sent back as `{[f.json_name for f in ep.fields if f.rust_name == ep.cursor_field][0]}`) until the last page.")
            w("    ///")
            w("    /// Each page is one billed request. Stop early by dropping the stream or with")
            w("    /// `StreamExt::take`. Call `.items()` on the result for a stream of items instead of pages.")
            w(f"    pub fn {ep.fn}_pages(self, req: {ep.req_name}) -> crate::Pages<{ep.resp_name}> {{")
            w(f"        crate::pagination::cursor_pages(self.client.clone(), {rust_str(full_path)}, req, {str(ep.has_timeout).lower()})")
            w("    }")
        w("")
    w("}")
    w("")

    # Blocking API
    w('#[cfg(feature = "blocking")]')
    w(f"/// Blocking version of [`{api_name}`]. Get one with [`blocking::Client::{mod}`](crate::blocking::Client::{mod}).")
    w("#[derive(Clone, Copy, Debug)]")
    w(f"pub struct {blocking_name}<'a> {{")
    w("    pub(crate) client: &'a crate::blocking::Client,")
    w("}")
    w("")
    w('#[cfg(feature = "blocking")]')
    w(f"impl<'a> {blocking_name}<'a> {{")
    for ep in endpoints:
        ret = "crate::Media" if ep.binary else ep.resp_name
        w(f"    /// Blocking version of [`{api_name}::{ep.fn}`].")
        w(f"    pub fn {ep.fn}(&self, req: {ep.req_name}) -> Result<{ret}> {{")
        w(f"        self.client.block_on(self.client.inner().{mod}().{ep.fn}(req))")
        w("    }")
        if ep.paginated:
            w(f"    /// Blocking version of [`{api_name}::{ep.fn}_pages`]: an iterator over pages.")
            w(f"    pub fn {ep.fn}_pages(&self, req: {ep.req_name}) -> crate::blocking::PageIter<{ep.resp_name}> {{")
            w(f"        self.client.iter(self.client.inner().{mod}().{ep.fn}_pages(req))")
            w("    }")
    w("}")
    w("")

    # Request structs
    for req_name, ep in req_structs:
        w(f"/// Parameters for [`{api_name}::{ep.fn}`]: {ep.summary or ep.op_id}.")
        w("///")
        w(f"/// [Documentation]({ep.doc_url})")
        w("#[derive(Clone, Debug, Default, PartialEq, Serialize)]")
        w("#[non_exhaustive]")
        w(f"pub struct {req_name} {{")
        for f in ep.fields:
            L.extend(doc_lines(f.doc or f"The `{f.json_name}` parameter.", "    "))
            is_header = any(h[1] is f for h in ep.header_fields)
            if is_header:
                w("    #[serde(skip)]")
            else:
                if f.json_name != f.rust_name:
                    w(f"    #[serde(rename = {rust_str(f.json_name)})]")
            if f.required:
                if not is_header:
                    if f.rust_type == "serde_json::Value":
                        w('    #[serde(skip_serializing_if = "serde_json::Value::is_null")]')
                w(f"    pub {f.rust_name}: {f.rust_type},")
            else:
                if not is_header:
                    w('    #[serde(skip_serializing_if = "Option::is_none")]')
                w(f"    pub {f.rust_name}: Option<{f.rust_type}>,")
        w("}")
        w("")
        w(f"impl {req_name} {{")
        req_fields = [f for f in ep.fields if f.required]
        args = ", ".join(f"{f.rust_name}: {setter_arg(f)}" for f in req_fields)
        w(f"    /// New parameters{' with the required fields' if req_fields else ''}; set the optional ones with the builder methods.")
        if req_fields:
            w("    #[allow(clippy::too_many_arguments)]")
        w(f"    pub fn new({args}) -> Self {{")
        w("        Self {")
        for f in req_fields:
            w(f"            {f.rust_name}: {setter_conv(f, f.rust_name)},")
        if len(req_fields) != len(ep.fields):
            w("            ..Default::default()")
        w("        }")
        w("    }")
        for f in ep.fields:
            w("")
            first = (f.doc or f.json_name).split("\n")[0]
            L.extend(doc_lines(f"Sets `{f.json_name}`: {first}", "    "))
            w(f"    pub fn {f.rust_name}(mut self, value: {setter_arg(f)}) -> Self {{")
            if f.required:
                w(f"        self.{f.rust_name} = {setter_conv(f, 'value')};")
            else:
                w(f"        self.{f.rust_name} = Some({setter_conv(f, 'value')});")
            w("        self")
            w("    }")
        w("}")
        w("")
        if ep.paginated:
            w(f"impl crate::pagination::CursorRequest for {req_name} {{")
            w("    fn set_cursor(&mut self, cursor: Option<String>) {")
            w(f"        self.{ep.cursor_field} = cursor;")
            w("    }")
            w("    fn cursor(&self) -> Option<&str> {")
            w(f"        self.{ep.cursor_field}.as_deref()")
            w("    }")
            w("}")
            w("")

    # Response structs
    for name in m.order:
        st = m.structs[name]
        ep = next((e for e in endpoints if e.resp_name == name), None)
        if ep is not None:
            w(f"/// Response of [`{api_name}::{ep.fn}`]: {ep.summary or ep.op_id}.")
            if st.doc:
                w("///")
                L.extend(doc_lines(st.doc, ""))
            w("///")
            w(f"/// [Documentation]({ep.doc_url})")
        elif st.doc:
            L.extend(doc_lines(st.doc, ""))
        else:
            w(f"/// Part of a {display} response.")
        w("#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]")
        w("#[non_exhaustive]")
        w(f"pub struct {name} {{")
        for f in st.fields:
            L.extend(doc_lines(f.doc or f"The `{f.json_name}` field.", "    "))
            ren = f", rename = {rust_str(f.json_name)}" if f.json_name != f.rust_name else ""
            if f.kind == "vec":
                w(f'    #[serde(default, deserialize_with = "crate::de::lenient_vec", skip_serializing_if = "Vec::is_empty"{ren})]')
                w(f"    pub {f.rust_name}: Vec<{f.rust_type}>,")
            elif f.kind == "value":
                w(f'    #[serde(default, skip_serializing_if = "Option::is_none"{ren})]')
                w(f"    pub {f.rust_name}: Option<serde_json::Value>,")
            else:
                w(f'    #[serde(default, deserialize_with = "crate::de::lenient", skip_serializing_if = "Option::is_none"{ren})]')
                w(f"    pub {f.rust_name}: Option<{f.rust_type}>,")
        w("    /// Fields this SDK version does not know yet, kept as they came.")
        w("    #[serde(flatten)]")
        w("    pub extra: serde_json::Map<String, serde_json::Value>,")
        w("}")
        w("")
        if ep is not None and ep.paginated:
            fields_by = {f.json_name: f for f in st.fields}
            nc = fields_by["nextCursor"]
            hm = fields_by.get("hasMore")
            pt = fields_by.get("partial")
            w(f"impl crate::pagination::CursorPage for {name} {{")
            if nc.kind == "opt" and nc.rust_type == "String":
                w("    fn next_cursor(&self) -> Option<&str> {")
                w("        self.next_cursor.as_deref()")
                w("    }")
            else:
                w("    fn next_cursor(&self) -> Option<&str> {")
                w("        self.next_cursor.as_ref().and_then(|v| v.as_str())")
                w("    }")
            if hm is not None and hm.kind == "opt" and hm.rust_type == "bool":
                w("    fn has_more(&self) -> Option<bool> {")
                w(f"        self.{hm.rust_name}")
                w("    }")
            if pt is not None and pt.kind == "opt" and pt.rust_type == "bool":
                w("    fn is_partial(&self) -> bool {")
                w(f"        self.{pt.rust_name}.unwrap_or(false)")
                w("    }")
            w("}")
            w("")
            if ep.items_field is not None:
                itf = ep.items_field
                w(f"impl crate::pagination::HasItems for {name} {{")
                w(f"    type Item = {itf.rust_type};")
                w("    fn into_items(self) -> Vec<Self::Item> {")
                w(f"        self.{itf.rust_name}")
                w("    }")
                w("}")
                w("")

    return "\n".join(L) + "\n", endpoints, fixtures


def setter_arg(f: ReqField) -> str:
    return {
        "into_string": "impl Into<String>",
        "plain": f.rust_type if f.rust_type == "bool" else f"impl Into<{f.rust_type}>",
        "vec_string": "impl IntoIterator<Item = impl Into<String>>",
        "vec": f"impl IntoIterator<Item = impl Into<{f.rust_type[4:-1]}>>",
        "vec_value": "impl IntoIterator<Item = serde_json::Value>",
        "value": "impl Into<serde_json::Value>",
    }[f.setter_kind]


def setter_conv(f: ReqField, v: str) -> str:
    return {
        "into_string": f"{v}.into()",
        "plain": v if f.rust_type == "bool" else f"{v}.into()",
        "vec_string": f"{v}.into_iter().map(Into::into).collect()",
        "vec": f"{v}.into_iter().map(Into::into).collect()",
        "vec_value": f"{v}.into_iter().collect()",
        "value": f"{v}.into()",
    }[f.setter_kind]


README = ROOT / "README.md"
LLMS = ROOT / "llms.txt"


def write_docs(index: list[dict]) -> None:
    """README endpoint table (between markers) and llms.txt, from the endpoint index."""
    by_platform: dict[str, list[dict]] = {}
    for e in index:
        by_platform.setdefault(e["platform"], []).append(e)
    rows = ["| Platform | Client method | Endpoints |", "| --- | --- | --- |"]
    for slug, display in PLATFORMS.items():
        eps = by_platform[slug]
        mod = snake(slug)
        links = " · ".join(f"[`{e['rustMethod'].split('.')[-1]}`]({e['docs']})" for e in eps)
        rows.append(f"| [{display}]({DOCS}/{slug}) | `client.{mod}()` | {links} |")
    table = "\n".join(rows)
    total = len(index)
    if README.exists():
        text = README.read_text()
        text = re.sub(r"(<!-- endpoints:start -->).*?(<!-- endpoints:end -->)",
                      lambda m: f"{m.group(1)}\n{table}\n\n{total} endpoints across {len(PLATFORMS) - 1} platforms plus your account.\n{m.group(2)}",
                      text, flags=re.S)
        README.write_text(text)

    L = [
        "# FetchLayer Rust SDK",
        "",
        "> The official Rust SDK for FetchLayer (https://fetchlayer.dev/), the public-data API for 41 platforms: "
        "Reddit, X/Twitter, TikTok, Instagram, YouTube, Threads, Bluesky, app stores, ad libraries, review sites, "
        "Shopify, Amazon, eBay, Google/Bing/DuckDuckGo search and more. Crate `fetchlayer` on crates.io: async "
        "(tokio + reqwest, rustls), a typed request and response struct for every endpoint, cursor pagination as "
        "streams, typed errors with automatic Retry-After retries, and an optional blocking client.",
        "",
        "No code needed: `npx fetchlayer` adds the FetchLayer MCP server (https://mcp.fetchlayer.dev) to Claude Code, "
        "Codex, Cursor, VS Code, Antigravity, OpenCode and Hermes, with free signup.",
        "",
        "## Install and auth",
        "",
        "- `cargo add fetchlayer` and `cargo add tokio --features full` (Rust 1.85+).",
        "- API key: https://fetchlayer.dev/signin (30 free requests, no card). Put it in the `FETCHLAYER_API_KEY` env var.",
        "- `let client = fetchlayer::Client::from_env()?;` sends `Authorization: Bearer <key>` to https://api.fetchlayer.dev.",
        "",
        "## The one pattern",
        "",
        "```rust",
        "let client = fetchlayer::Client::from_env()?;",
        "let page = client.reddit().search(fetchlayer::reddit::SearchRequest::new(\"rust async\").limit(10)).await?;",
        "for post in &page.items { println!(\"{:?} {:?}\", post.title, post.score); }",
        "```",
        "",
        "`client.<platform>()` returns the platform's endpoints; each endpoint is `method(XxxRequest) -> Result<XxxResponse>` "
        "in module `fetchlayer::<platform>`. `XxxRequest::new(required...)` plus one setter per optional parameter. "
        "Response fields are `Option<T>` / `Vec<T>`, snake_case of the API's camelCase names; unknown fields land in `extra`.",
        "Paginated endpoints add `method_pages(req)`: a stream of pages following `nextCursor`; `.items()` streams the items. "
        "Errors are `fetchlayer::Error`; `Error::Api` carries `code` (`ErrorCode`), `retryable`, `retry_after`, `request_id`. "
        "429/503 are retried twice by default, honouring Retry-After.",
        "",
        "## Docs",
        "",
        "- README: https://github.com/fetchlayer-dev/fetchlayer-rust#readme",
        "- Agent guide: https://github.com/fetchlayer-dev/fetchlayer-rust/blob/main/AGENTS.md",
        "- API reference: https://docs.rs/fetchlayer",
        "- API docs: https://fetchlayer.dev/documentation",
        "- MCP server: https://fetchlayer.dev/mcp",
        "- Pricing: https://fetchlayer.dev/pricing ($1.99 per 1,000 requests pay-as-you-go; failed requests are not billed)",
        "",
        "## Endpoints",
        "",
        "Format: `client.<platform>().<method>(<Request>)` → `<Response>` (HTTP route): summary. Docs URL.",
        "",
    ]
    for slug, display in PLATFORMS.items():
        L.append(f"### {display}")
        L.append("")
        L.append(f"Module `fetchlayer::{snake(slug)}`. Docs: {DOCS}/{slug}")
        L.append("")
        for e in by_platform[slug]:
            pages = " Paginated: also `" + e["rustMethod"].split(".")[-1] + "_pages`." if e["paginated"] else ""
            L.append(f"- `{e['rustMethod']}({e['request']})` → `{e['response']}` ({e['method']} {e['path']}): {e['summary'].rstrip('.')}.{pages} {e['docs']}")
        L.append("")
    LLMS.write_text("\n".join(L))


def main() -> int:
    overrides = load_overrides()
    specs = {}
    for slug in PLATFORMS:
        p = SPEC_DIR / f"{slug}.json"
        if not p.exists():
            print(f"missing spec: {p}", file=sys.stderr)
            return 1
        specs[slug] = json.loads(p.read_text())
    unknown = sorted(p.stem for p in SPEC_DIR.glob("*.json") if p.stem not in PLATFORMS)
    if unknown:
        print(f"new platform(s) with no display name, add them to PLATFORMS: {unknown}", file=sys.stderr)
        return 1

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    for old in OUT_DIR.glob("*.rs"):
        old.unlink()
    FIXTURE_DIR.mkdir(parents=True, exist_ok=True)
    for old in FIXTURE_DIR.glob("*/*.json"):
        old.unlink()

    all_eps: list[Endpoint] = []
    all_fixtures = []
    for slug, spec in specs.items():
        apply_overrides(slug, spec, overrides)
        code, eps, fixtures = gen_platform(slug, spec)
        (OUT_DIR / f"{snake(slug)}.rs").write_text(code)
        all_eps.extend(eps)
        all_fixtures.extend(fixtures)

    # mod.rs ---------------------------------------------------------------
    L = [
        "//! @generated by `codegen/generate.py`. Do not edit by hand.",
        "",
    ]
    for slug in PLATFORMS:
        mod = snake(slug)
        L.append(f'#[cfg(feature = "{slug}")]')
        L.append(f'#[cfg_attr(docsrs, doc(cfg(feature = "{slug}")))]')
        L.append(f"pub mod {mod};")
    L.append("")
    L.append("impl crate::Client {")
    for slug, display in PLATFORMS.items():
        mod = snake(slug)
        n = sum(1 for e in all_eps if e.slug == slug)
        L.append(f"    /// {display} endpoints ({n}). [Documentation]({DOCS}/{slug})")
        L.append(f'    #[cfg(feature = "{slug}")]')
        L.append(f'    #[cfg_attr(docsrs, doc(cfg(feature = "{slug}")))]')
        L.append(f"    pub fn {mod}(&self) -> {mod}::{pascal(slug)}Api<'_> {{")
        L.append(f"        {mod}::{pascal(slug)}Api {{ client: self }}")
        L.append("    }")
    L.append("}")
    L.append("")
    L.append('#[cfg(feature = "blocking")]')
    L.append("impl crate::blocking::Client {")
    for slug, display in PLATFORMS.items():
        mod = snake(slug)
        L.append(f"    /// {display} endpoints, blocking.")
        L.append(f'    #[cfg(feature = "{slug}")]')
        L.append(f'    #[cfg_attr(docsrs, doc(cfg(feature = "{slug}")))]')
        L.append(f"    pub fn {mod}(&self) -> {mod}::{pascal(slug)}BlockingApi<'_> {{")
        L.append(f"        {mod}::{pascal(slug)}BlockingApi {{ client: self }}")
        L.append("    }")
    L.append("}")
    L.append("")
    L.append("/// Every platform this SDK version covers: (slug, display name, endpoint count).")
    L.append("pub const PLATFORMS: &[(&str, &str, usize)] = &[")
    for slug, display in PLATFORMS.items():
        n = sum(1 for e in all_eps if e.slug == slug)
        L.append(f"    ({rust_str(slug)}, {rust_str(display)}, {n}),")
    L.append("];")
    L.append("")
    (OUT_DIR / "mod.rs").write_text("\n".join(L))

    # fixtures + tests -------------------------------------------------------
    T = [
        "//! Every documented response example must deserialize into its type without",
        "//! losing data. @generated by `codegen/generate.py`. Do not edit by hand.",
        "#![allow(non_snake_case)]",
        "",
        "mod common;",
        "",
    ]
    for mod, fn, resp_name, example in all_fixtures:
        d = FIXTURE_DIR / mod
        d.mkdir(parents=True, exist_ok=True)
        (d / f"{fn}.json").write_text(json.dumps(example, ensure_ascii=False, indent=1) + "\n")
        slug = next(s for s in PLATFORMS if snake(s) == mod)
        T.append(f'#[cfg(feature = "{slug}")]')
        T.append("#[test]")
        T.append(f"fn {mod}__{fn}() {{")
        T.append(
            f'    common::assert_lossless::<fetchlayer::{mod}::{resp_name}>(include_str!("fixtures/spec/{mod}/{fn}.json"), "{mod}/{fn}");'
        )
        T.append("}")
        T.append("")
    TEST_FILE.parent.mkdir(parents=True, exist_ok=True)
    TEST_FILE.write_text("\n".join(T))

    # live-sample test: every saved live response must decode losslessly too.
    LV = [
        "//! Runs every saved live response (`live-samples/`, made by",
        "//! `codegen/live_check.py fetch`, gitignored) through its type and requires",
        "//! nothing is lost. Without samples it checks nothing and passes.",
        "//! @generated by `codegen/generate.py`. Do not edit by hand.",
        "",
        "mod common;",
        "",
        "#[test]",
        "fn live_samples_are_lossless() {",
        '    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("live-samples");',
        "    let mut checked = 0;",
        "    let mut failures = Vec::new();",
        "    for (name, check) in CHECKS {",
        '        let Ok(text) = std::fs::read_to_string(root.join(format!("{name}.json"))) else { continue };',
        "        let sample: serde_json::Value = serde_json::from_str(&text).unwrap();",
        '        if sample["status"] != 200 { continue; }',
        '        let body = sample["body"].to_string();',
        "        if let Err(e) = std::panic::catch_unwind(|| check(&body, name)) {",
        '            failures.push(e.downcast_ref::<String>().cloned().unwrap_or_else(|| name.to_string()));',
        "        }",
        "        checked += 1;",
        "    }",
        '    eprintln!("checked {checked} live samples");',
        '    assert!(failures.is_empty(), "{} of {checked} samples failed:\\n{}", failures.len(), failures.join("\\n"));',
        "}",
        "",
        "type Check = fn(&str, &str);",
        "",
        "const CHECKS: &[(&str, Check)] = &[",
    ]
    for e in all_eps:
        if e.binary:
            continue
        LV.append(f'    #[cfg(feature = "{e.slug}")]')
        LV.append(f'    ("{e.mod}/{e.fn}", |j, n| common::assert_lossless::<fetchlayer::{e.mod}::{e.resp_name}>(j, n)),')
    LV.append("];")
    (ROOT / "tests" / "live_samples.rs").write_text("\n".join(LV) + "\n")

    # Cargo features -----------------------------------------------------------
    cargo = ROOT / "Cargo.toml"
    if cargo.exists():
        text = cargo.read_text()
        start, end = "# >>> generated platform features", "# <<< generated platform features"
        block = [start]
        block.append("all-platforms = [" + ", ".join(rust_str(s) for s in PLATFORMS) + "]")
        for s in PLATFORMS:
            block.append(f"{s} = []")
        block.append(end)
        text = re.sub(re.escape(start) + r".*?" + re.escape(end), "\n".join(block), text, flags=re.S)
        cargo.write_text(text)

    # endpoint index ------------------------------------------------------------
    index = [
        {
            "platform": e.slug,
            "platformName": PLATFORMS[e.slug],
            "module": e.mod,
            "method": e.method,
            "path": f"/{e.slug}{PATH_OVERRIDES.get((e.slug, e.path), e.path)}",
            "specPath": e.path,
            "operationId": e.op_id,
            "rustMethod": f"{e.mod}().{e.fn}",
            "request": e.req_name,
            "response": "Media" if e.binary else e.resp_name,
            "summary": e.summary,
            "docs": e.doc_url,
            "paginated": e.paginated,
            "timeoutMs": e.has_timeout,
            "requestExample": e.req_example,
        }
        for e in all_eps
    ]
    INDEX_FILE.write_text(json.dumps(index, ensure_ascii=False, indent=1) + "\n")
    write_docs(index)
    print(f"generated {len(PLATFORMS)} modules, {len(all_eps)} endpoints, {len(all_fixtures)} example tests, "
          f"{sum(e.paginated for e in all_eps)} paginated")
    return 0


if __name__ == "__main__":
    sys.exit(main())
