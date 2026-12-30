#!/bin/sh
set -eu
umask 077

# Only bootstrap the default location on a new volume. A typo in a restore
# path or a damaged existing database must never start a fresh server.
if [ "${1:-}" = serve ] && [ "${2:-}" = /data/server ] && [ ! -e /data/server ]; then
    dayplify-server init /data/server
fi
exec dayplify-server "$@"
