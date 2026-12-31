#!/bin/sh
# Runs the macOS Xbox proof host (`mac_host`) against a fresh, isolated demo server + Postgres +
# local artwork/media server using `./up`-style sample fixtures.
#
# Never touches `~/.streams`, never touches ports 18420, 18432, 18427-18429, or 18961, and stops
# every process it starts on exit.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/../../.." && pwd)
cd "$root"

OUT_DIR="${1:-${TMPDIR:-/tmp}/xbox-journey-out}"
if [ $# -ge 1 ]; then shift; fi

SERVER_PORT="${SERVER_PORT:-18455}"
PG_PORT="${PG_PORT:-18456}"
ART_PORT="${ART_PORT:-18457}"

WORK="${TMPDIR:-/tmp}/streams-xbox-demo"
PG_BIN="${PG_BIN:-$(dirname "$(ls -d "$HOME"/.streams/postgres/*/bin/initdb 2>/dev/null | head -n 1)" 2>/dev/null || true)}"
SERVER_BIN="${SERVER_BIN:-$root/target/debug/server}"
SAMPLE_DATA="${SAMPLE_DATA:-}"
SITE_SRC="${SITE_SRC:-}"
MAC_HOST_BIN="${MAC_HOST_BIN:-${TMPDIR:-/tmp}/streams-xbox-check/mac_host}"

if [ ! -x "$SERVER_BIN" ]; then
    echo "missing server binary at $SERVER_BIN" >&2
    exit 1
fi
if [ ! -x "$PG_BIN/initdb" ]; then
    echo "missing postgres binaries under $PG_BIN" >&2
    exit 1
fi
if [ ! -x "$MAC_HOST_BIN" ]; then
    echo "missing mac_host binary at $MAC_HOST_BIN (build it first)" >&2
    exit 1
fi

rm -rf "$WORK"
mkdir -p "$WORK/pgdata" "$WORK/logs" "$WORK/site/avatars" "$OUT_DIR"

cleanup() {
    set +e
    [ -f "$WORK/server.pid" ] && kill "$(cat "$WORK/server.pid")" 2>/dev/null
    [ -f "$WORK/art.pid" ] && kill "$(cat "$WORK/art.pid")" 2>/dev/null
    "$PG_BIN/pg_ctl" -D "$WORK/pgdata" -m immediate stop >/dev/null 2>&1
    rm -rf "$WORK"
}
trap cleanup EXIT INT TERM

# Copy read-only avatars and brand mark into our temp site root.
if [ -d "$SITE_SRC/avatars" ]; then
    cp -R "$SITE_SRC/avatars/"* "$WORK/site/avatars/"
fi
cp brand/streams/mark.svg "$WORK/site/mark.svg"

# Write a minimal local artwork + demo video server (deterministic PNG artwork per path so
# posters, backdrops, stills, and logos all load real image bytes over HTTP).
cat > "$WORK/art_server.py" <<'PY'
import hashlib, io, sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from PIL import Image, ImageDraw

PORT = int(sys.argv[1])
CACHE = {}

def palette(seed: str):
    h = hashlib.sha256(seed.encode()).digest()
    c1 = (24 + h[0] % 75, 22 + h[1] % 75, 36 + h[2] % 95)
    c2 = (70 + h[3] % 130, 55 + h[4] % 120, 80 + h[5] % 130)
    c3 = (150 + h[6] % 95, 130 + h[7] % 105, 145 + h[8] % 105)
    return c1, c2, c3, h

def make_png(path: str) -> bytes:
    if path in CACHE:
        return CACHE[path]
    low = path.lower()
    c1, c2, c3, h = palette(path)
    # Title logos arrive as .png files under /w500; render a wide transparent emblem so Contain
    # fits cleanly inside logo boxes instead of drawing a portrait poster box.
    if low.endswith(".png") or "logo" in low:
        w, hgt = 520, 140
        img = Image.new("RGBA", (w, hgt), (0, 0, 0, 0))
        d = ImageDraw.Draw(img)
        accent = (min(255, c3[0] + 40), min(255, c3[1] + 40), min(255, c3[2] + 40), 255)
        bar_w = 220 + (h[12] % 180)
        d.rounded_rectangle([0, 42, bar_w, 86], radius=14, fill=(255, 255, 255, 235))
        d.rounded_rectangle([0, 100, int(bar_w * 0.62), 116], radius=8, fill=accent)
        buf = io.BytesIO()
        img.save(buf, format="PNG")
        out = buf.getvalue()
        CACHE[path] = out
        return out
    if "/w342" in low or "/w500" in low or "poster" in low:
        w, hgt = 342, 513
    elif "/w300" in low or "still" in low:
        w, hgt = 459, 261
    else:
        w, hgt = 960, 540
    img = Image.new("RGB", (w, hgt), c1)
    d = ImageDraw.Draw(img)
    bands = 28
    for i in range(bands):
        t = i / max(1, bands - 1)
        r = int(c1[0] * (1 - t) + c2[0] * t)
        g = int(c1[1] * (1 - t) + c2[1] * t)
        b = int(c1[2] * (1 - t) + c2[2] * t)
        y0 = int(hgt * i / bands)
        y1 = int(hgt * (i + 1) / bands) + 1
        d.rectangle([0, y0, w, y1], fill=(r, g, b))
    # Stylized cinematic horizon / silhouette geometry so every tile is visually distinct.
    cx = int(w * (0.28 + (h[9] % 44) / 100.0))
    cy = int(hgt * (0.32 + (h[10] % 30) / 100.0))
    rad = int(min(w, hgt) * (0.22 + (h[11] % 18) / 100.0))
    d.ellipse([cx - rad, cy - rad, cx + rad, cy + rad], fill=c3)
    d.polygon([(0, hgt), (int(w * 0.35), int(hgt * 0.62)), (int(w * 0.72), int(hgt * 0.78)),
               (w, int(hgt * 0.56)), (w, hgt)], fill=(c1[0] // 2, c1[1] // 2, c1[2] // 2))
    buf = io.BytesIO()
    img.save(buf, format="PNG")
    out = buf.getvalue()
    CACHE[path] = out
    return out

class Handler(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass
    def do_GET(self):
        if self.path.endswith(".m3u8"):
            body = b"#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:4\n#EXTINF:4.0,\nseg.ts\n#EXT-X-ENDLIST\n"
            self.send_response(200)
            self.send_header("Content-Type", "application/vnd.apple.mpegurl")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        body = make_png(self.path)
        self.send_response(200)
        self.send_header("Content-Type", "image/png")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
PY

python3 "$WORK/art_server.py" "$ART_PORT" >"$WORK/logs/art.log" 2>&1 &
echo $! > "$WORK/art.pid"

# Initialize fresh temp Postgres on PG_PORT.
"$PG_BIN/initdb" -D "$WORK/pgdata" -U demo --auth=trust --no-sync >"$WORK/logs/initdb.log" 2>&1
"$PG_BIN/pg_ctl" -D "$WORK/pgdata" -l "$WORK/logs/pg.log" -o "-p $PG_PORT -k $WORK -h 127.0.0.1" start >/dev/null
"$PG_BIN/createdb" -h 127.0.0.1 -p "$PG_PORT" -U demo demo

DB_URL="postgres://demo@127.0.0.1:$PG_PORT/demo"
BRAND_NAME=$(python3 -c 'import json; print(json.load(open("brand.json"))["name"])')

# Export server environment + helper scripts to stop/start the demo server mid-journey.
cat > "$WORK/start_server.sh" <<SH
#!/bin/sh
set -eu
SERVER_LISTEN="127.0.0.1:$SERVER_PORT" \\
DATABASE_URL="$DB_URL" \\
DATA_MANIFEST="$SAMPLE_DATA/manifest.json" \\
DATA_PUBLIC_KEYS="$SAMPLE_DATA/sample_key.pem" \\
IMAGE_BASE="http://127.0.0.1:$ART_PORT" \\
WEB_ROOT="$WORK/site" \\
STRINGS_DIR="$root/strings" \\
BRAND_NAME="$BRAND_NAME" \\
SITE_ADDRESS="http://127.0.0.1:$SERVER_PORT" \\
OPEN_FILMS_FILE="$SAMPLE_DATA/films.json" \\
VISITOR_TIER="15" \\
DEV_JSON="true" \\
"$SERVER_BIN" serve >"$WORK/logs/server.log" 2>&1 &
echo \$! > "$WORK/server.pid"
for i in \$(seq 1 60); do
    if curl -sf "http://127.0.0.1:$SERVER_PORT/v1/ready" >/dev/null 2>&1; then
        exit 0
    fi
    sleep 0.25
done
echo "server failed to become ready:" >&2
tail -n 40 "$WORK/logs/server.log" >&2
exit 1
SH
chmod +x "$WORK/start_server.sh"

cat > "$WORK/stop_server.sh" <<SH
#!/bin/sh
set -eu
if [ -f "$WORK/server.pid" ]; then
    kill "\$(cat "$WORK/server.pid")" 2>/dev/null || true
    rm -f "$WORK/server.pid"
fi
for i in \$(seq 1 40); do
    if ! curl -sf "http://127.0.0.1:$SERVER_PORT/v1/ready" >/dev/null 2>&1; then
        exit 0
    fi
    sleep 0.1
done
exit 0
SH
chmod +x "$WORK/stop_server.sh"

# Run migrations and start the demo server.
DATABASE_URL="$DB_URL" "$SERVER_BIN" migrate >"$WORK/logs/migrate.log" 2>&1
"$WORK/start_server.sh"

# Seed one demo account + set real avatars on its profiles via standard HTTP API.
EMAIL="demo@example.test"
PASS="DemoPass123!"
TOKEN=$(python3 - <<PY
import json, sys, urllib.error, urllib.request
base = "http://127.0.0.1:$SERVER_PORT"

def call(path, method="GET", body=None, token=None):
    headers = {"Accept": "application/json", "Api-Version": "2026-11-05"}
    data = None
    if body is not None:
        headers["Content-Type"] = "application/json"
        data = json.dumps(body).encode()
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(base + path, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req) as resp:
            return json.loads(resp.read())
    except urllib.error.HTTPError as e:
        print(f"HTTP {e.code} on {method} {path}: {e.read().decode(errors='replace')}", file=sys.stderr)
        raise

call("/v1/auth/signup", "POST", {
    "email": "$EMAIL", "password": "$PASS", "first_name": "Alex", "last_name": "Viewer"
})
signed = call("/v1/auth/password", "POST", {"email": "$EMAIL", "password": "$PASS"})
tok = signed["access_token"]
profs = call("/v1/profiles", "GET", token=tok)["profiles"]
avatars = ["/avatars/fern.webp", "/avatars/orange.webp"]
for idx, prof in enumerate(profs):
    call(f"/v1/profiles/{prof['id']}", "PATCH", {"avatar": avatars[idx % len(avatars)]}, token=tok)
print(tok)
PY
)
[ -n "$TOKEN" ]

# Run the full scripted journey!
"$MAC_HOST_BIN" \
    --server "http://127.0.0.1:$SERVER_PORT" \
    --email "$EMAIL" \
    --password "$PASS" \
    --out "$OUT_DIR" \
    --stop-server-cmd "$WORK/stop_server.sh" \
    --start-server-cmd "$WORK/start_server.sh" \
    "$@"
