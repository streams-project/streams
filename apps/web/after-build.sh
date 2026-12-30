#!/bin/sh
# Post-build pass on `$TRUNK_STAGING_DIR`:
# 1. Moves Trunk's inline module loader out of `index.html` (CSP forbids inline scripts).
# 2. Content-hashes `boot.js`, `player.js`, `hls.light.min.js`, and `fonts/inter-latin.woff2` so
#    `server-api/src/site.rs::is_hashed_asset` serves every static asset with immutable caching.
# 3. Minifies staged `style-*.css`, `player-*.js`, and `web-*.js` and updates SRI `sha384` hashes.
# 4. Preloads the hashed Latin font so first paint does not wait for CSS parsing.
set -eu

python3 - "$TRUNK_STAGING_DIR" <<'PY'
import base64
import hashlib
import re
import sys
from pathlib import Path

stage = Path(sys.argv[1])
index_path = stage / "index.html"
html = index_path.read_text(encoding="utf-8")


def short_hash(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()[:16]


def sri_sha384(data: bytes) -> str:
    return "sha384-" + base64.b64encode(hashlib.sha384(data).digest()).decode("ascii")


def minify_css(text: str) -> str:
    out = []
    i = 0
    n = len(text)
    in_str = None
    while i < n:
        ch = text[i]
        if in_str:
            out.append(ch)
            if ch == "\\" and i + 1 < n:
                i += 1
                out.append(text[i])
            elif ch == in_str:
                in_str = None
            i += 1
            continue
        if ch in ('"', "'"):
            in_str = ch
            out.append(ch)
            i += 1
            continue
        if ch == "/" and i + 1 < n and text[i + 1] == "*":
            end = text.find("*/", i + 2)
            if end == -1:
                break
            i = end + 2
            continue
        if ch.isspace():
            if out and not out[-1].isspace():
                out.append(" ")
            i += 1
            continue
        out.append(ch)
        i += 1
    collapsed = "".join(out).strip()

    res = []
    i = 0
    n = len(collapsed)
    in_str = None
    while i < n:
        ch = collapsed[i]
        if in_str:
            res.append(ch)
            if ch == "\\" and i + 1 < n:
                i += 1
                res.append(collapsed[i])
            elif ch == in_str:
                in_str = None
            i += 1
            continue
        if ch in ('"', "'"):
            in_str = ch
            res.append(ch)
            i += 1
            continue
        if ch == " ":
            prev = res[-1] if res else ""
            nxt = collapsed[i + 1] if i + 1 < n else ""
            if prev in "{};,>:" or nxt in "{};,>":
                i += 1
                continue
        if ch == ";" and i + 1 < n and collapsed[i + 1] == "}":
            i += 1
            continue
        res.append(ch)
        i += 1
    return "".join(res)


def minify_js(text: str) -> str:
    out = []
    i = 0
    n = len(text)
    in_str = None
    while i < n:
        ch = text[i]
        if in_str:
            out.append(ch)
            if ch == "\\" and i + 1 < n:
                i += 1
                out.append(text[i])
            elif ch == in_str:
                in_str = None
            i += 1
            continue
        if ch in ('"', "'", "`"):
            in_str = ch
            out.append(ch)
            i += 1
            continue
        if ch == "/" and i + 1 < n and text[i + 1] == "/":
            end = text.find("\n", i + 2)
            if end == -1:
                break
            out.append("\n")
            i = end + 1
            continue
        if ch == "/" and i + 1 < n and text[i + 1] == "*":
            end = text.find("*/", i + 2)
            if end == -1:
                break
            i = end + 2
            continue
        out.append(ch)
        i += 1
    lines = [line.strip() for line in "".join(out).splitlines() if line.strip()]
    return "\n".join(lines) + "\n"


# 1. Extract inline module loader script from index.html
boot_re = re.compile(r'<script type="module">\s*(.*?)\s*</script>', re.DOTALL)
boot_match = boot_re.search(html)
if not boot_match:
    raise SystemExit("after-build.sh: missing inline module script in index.html")
boot_js = boot_match.group(1).strip() + "\n"
html = html[: boot_match.start()] + html[boot_match.end() :]

# 2. Hash hls.light.min.js
hls_path = stage / "hls.light.min.js"
hls_href = "/hls.light.min.js"
if hls_path.is_file():
    hls_bytes = hls_path.read_bytes()
    hls_name = f"hls.light.min-{short_hash(hls_bytes)}.js"
    (stage / hls_name).write_bytes(hls_bytes)
    hls_path.unlink()
    hls_href = f"/{hls_name}"

# 3. Update HLS path, minify, and hash player.js
player_path = stage / "player.js"
if player_path.is_file():
    player_src = player_path.read_text(encoding="utf-8")
    player_src = player_src.replace('"/hls.light.min.js"', f'"{hls_href}"')
    player_bytes = minify_js(player_src).encode("utf-8")
    player_name = f"player-{short_hash(player_bytes)}.js"
    (stage / player_name).write_bytes(player_bytes)
    player_path.unlink()
    html = html.replace('src="/player.js"', f'src="/{player_name}"')

# 4. Hash fonts/inter-latin.woff2 and preload it in index.html
font_path = stage / "fonts" / "inter-latin.woff2"
font_href = "/fonts/inter-latin.woff2"
if font_path.is_file():
    font_bytes = font_path.read_bytes()
    font_name = f"inter-latin-{short_hash(font_bytes)}.woff2"
    (stage / "fonts" / font_name).write_bytes(font_bytes)
    font_path.unlink()
    font_href = f"/fonts/{font_name}"
    preload_tag = (
        f'<link rel="preload" href="{font_href}" as="font" '
        f'type="font/woff2" crossorigin="anonymous"/>'
    )
    html = html.replace("</head>", preload_tag + "</head>", 1)

# 5. Update font URL, minify, rehash, and update SRI for style-*.css
for css_path in sorted(stage.glob("style-*.css")):
    old_name = css_path.name
    css_src = css_path.read_text(encoding="utf-8")
    css_src = css_src.replace("/fonts/inter-latin.woff2", font_href)
    css_bytes = minify_css(css_src).encode("utf-8")
    new_name = f"style-{short_hash(css_bytes)}.css"
    new_sri = sri_sha384(css_bytes)
    css_path.unlink()
    (stage / new_name).write_bytes(css_bytes)
    html = re.sub(
        rf'href="/{re.escape(old_name)}"\s+integrity="sha384-[^"]+"',
        f'href="/{new_name}" integrity="{new_sri}"',
        html,
    )

# 6. Minify, rehash, and update SRI + boot import for wasm-bindgen glue web-*.js
for glue_path in sorted(stage.glob("web-*.js")):
    old_name = glue_path.name
    glue_bytes = minify_js(glue_path.read_text(encoding="utf-8")).encode("utf-8")
    new_name = f"web-{short_hash(glue_bytes)}.js"
    new_sri = sri_sha384(glue_bytes)
    glue_path.unlink()
    (stage / new_name).write_bytes(glue_bytes)
    html = re.sub(
        rf'href="/{re.escape(old_name)}"(\s+crossorigin="anonymous")?\s+integrity="sha384-[^"]+"',
        lambda m: f'href="/{new_name}"{m.group(1) or ""} integrity="{new_sri}"',
        html,
    )
    boot_js = boot_js.replace(f"/{old_name}", f"/{new_name}")

# 7. Write hashed boot-<hash>.js and link it from index.html
boot_bytes = boot_js.encode("utf-8")
boot_name = f"boot-{short_hash(boot_bytes)}.js"
(stage / boot_name).write_bytes(boot_bytes)
html = html.replace("</head>", f'<script src="/{boot_name}" type="module"></script></head>', 1)

index_path.write_text(html, encoding="utf-8")
PY
