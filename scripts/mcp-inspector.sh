#!/usr/bin/env bash
# Starts the MCP Inspector (web UI) preconfigured for the local perampa server.
#
#   scripts/mcp-inspector.sh            # local cluster started with Tilt
#   PERAMPA_URL=https://perampa-stg.alin.qoffice.ro scripts/mcp-inspector.sh   # any other environment
#
# What it sets up:
#   - a read-only Inspector config in .local/mcp-inspector/mcp.json (git-ignored) with one Streamable HTTP server,
#     perampa, at the MCP URL (the base URL of the environment);
#   - NODE_EXTRA_CA_CERTS pointing at the local dev root CA exported by scripts/setup-local-cluster.sh, so the
#     Inspector's Node backend trusts the local HTTPS certificate (your browser trusts it through the system keychain).
#
# Sign-in: perampa answers 401 with a pointer to its OAuth metadata (/.well-known/oauth-protected-resource), which
# names the local Rauthy issuer (<base URL>/auth/v1). In the Inspector press Connect (or the OAuth/Authentication
# button): it discovers the issuer, registers itself (dynamic client registration) and opens the Rauthy login page.
# No client id or secret has to be entered by hand. Needs Node ^22.23.4, ^24.22.1 or >=26.12.1.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
URL="${PERAMPA_URL:-https://perampa-local.alin.qoffice.ro}"
URL="${URL%/}"
CA="$ROOT/.local/ca/perampa-dev-root-ca.crt"
DIR="$ROOT/.local/mcp-inspector"

command -v node >/dev/null || { echo "node is required (see the version note in this script)." >&2; exit 1; }
command -v npx >/dev/null || { echo "npx is required." >&2; exit 1; }

mkdir -p "$DIR"
cat > "$DIR/mcp.json" <<JSON
{
  "mcpServers": {
    "perampa": {
      "type": "streamable-http",
      "url": "$URL"
    }
  }
}
JSON

if [ -f "$CA" ]; then
  export NODE_EXTRA_CA_CERTS="$CA"
elif [ "${URL#https://perampa-local.alin.qoffice.ro}" != "$URL" ]; then
  echo "Dev CA not found at $CA: run scripts/setup-local-cluster.sh first, or the Inspector will not trust the local HTTPS certificate." >&2
fi

echo "MCP server : $URL"
echo "OIDC issuer: $URL/auth/v1 (discovered through $URL/.well-known/oauth-protected-resource)"
echo "Config file: $DIR/mcp.json"
echo

exec npx -y @modelcontextprotocol/inspector --config "$DIR/mcp.json" "$@"
