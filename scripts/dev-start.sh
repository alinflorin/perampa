#!/bin/sh
# Entry point of Dockerfile.dev: landing page watch build in the background, cargo watch in the foreground.
set -u

cd /app/landing
# One full build first (prerendered pages such as /terms and /privacy need the whole pipeline); failures are not fatal.
if [ ! -f dist/index.html ]; then
  npm run build || echo "initial landing build failed: the server starts anyway"
fi
# Keep the prerendered pages already in dist/ when the watcher rebuilds (it only rebuilds the SPA entry).
npx vite build --watch --emptyOutDir=false 2>&1 | sed -u 's/^/[landing] /' &

cd /app
exec cargo watch -q -w src -w migrations -w Cargo.toml -x run
