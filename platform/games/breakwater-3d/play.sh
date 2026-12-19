#!/usr/bin/env bash
set -euo pipefail

PORT="${1:-8790}"
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
URL="http://localhost:${PORT}"

echo "Serving Signal at Breakwater Point (3D) at ${URL}"
if command -v open >/dev/null 2>&1; then
  (sleep 0.5 && open "${URL}") >/dev/null 2>&1 &
fi

exec python3 -m http.server "${PORT}" --bind localhost --directory "${DIR}"
