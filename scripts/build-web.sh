#!/usr/bin/env sh
# Use the footprint alias, or opt into a standalone cold build with --cold.
# --verify checks the generated assets without publishing to dist/web.
# The Python runner selects the matching CLI and holds the lease through packaging.
set -eu
cd "$(dirname "$0")/.."
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) python=python ;;
  *) python=python3 ;;
esac
exec "$python" -B scripts/package.py "$@"
