#!/usr/bin/env bash
# Run on a local Linux Docker host with Compose v2, curl and OpenSSL.
set -euo pipefail
cd "$(dirname "$0")/.."

# Never load a deployment's .env, publish its port or reuse its data volume.
project="dayplify-test-$(openssl rand -hex 10)"
unset DAYPLIFY_ADMIN_TOKEN DAYPLIFY_DATA_DIR
unset DAYPLIFY_METRICS_TOKEN DAYPLIFY_MAX_ACCOUNTS DAYPLIFY_PASSWORD_WORKERS DAYPLIFY_TRANSFER_WORKERS
export DAYPLIFY_PORT=0
compose() {
    docker compose --env-file /dev/null -f compose.yaml -p "$project" "$@"
}
cleanup() {
    compose down --volumes --rmi local
}
trap cleanup EXIT

start() {
    compose up -d --wait --wait-timeout 60 "$@"
    local address
    address=$(compose port server 45821)
    [[ $address == 127.0.0.1:* ]]
    base="http://$address"
    expect 200 /healthz
}
expect() {
    local status=$1 path=$2 actual
    shift 2
    actual=$(curl -sS --noproxy '*' --max-time 10 -o /dev/null -w '%{http_code}' "$base$path" "$@")
    if [[ $actual != "$status" ]]; then
        echo "$path returned $actual, expected $status" >&2
        exit 1
    fi
}

credentials='{"username":"SmokeUser","password":"temporary-test-password"}'
start --build
compose exec -T server cat /usr/share/doc/dayplify-server/LICENSE | cmp - LICENSE
expect 200 /account/
expect 200 /web/
expect 200 /web/web.js
expect 200 /web/web.css
expect 401 /v1/tasks
expect 401 /v1/me
expect 404 /metrics
expect 404 /admin/
expect 403 /v1/register --json "$credentials"

DAYPLIFY_ADMIN_TOKEN=$(openssl rand -hex 32)
export DAYPLIFY_ADMIN_TOKEN
export DAYPLIFY_METRICS_TOKEN=$(openssl rand -hex 32)
export DAYPLIFY_MAX_ACCOUNTS=3
export DAYPLIFY_PASSWORD_WORKERS=2
export DAYPLIFY_TRANSFER_WORKERS=4
start --force-recreate
expect 200 /admin/
expect 401 /admin/api/overview
auth="Authorization: Bearer $DAYPLIFY_ADMIN_TOKEN"
expect 401 /metrics -H "$auth"
expect 200 /metrics -H "Authorization: Bearer $DAYPLIFY_METRICS_TOKEN"
managed='{"username":"ManagedUser","password":"temporary-managed-password"}'
expect 201 /admin/api/accounts -H "$auth" --json "$managed"
expect 200 /v1/login --json "$managed"
portal=$(curl -fsS --noproxy '*' --max-time 10 "$base/v1/me/login" --json "$managed" |
    sed -n 's/.*"token":"\(dp_[0-9a-f]*\)".*/\1/p')
[[ ${#portal} == 67 ]]
me="Authorization: Bearer $portal"
expect 200 /v1/me -H "$me"
expect 401 /v1/info -H "$me"
expect 204 /v1/me/sessions/revoke-others -X POST -H "$me"
expect 204 /v1/logout -X POST -H "$me"
expect 401 /v1/me -H "$me"
expect 403 /v1/register --json "$credentials"
expect 200 /admin/api/events -H "$auth"
expect 204 /admin/api/registration -H "$auth" --json '{"open":true}'
expect 200 /v1/register --json "$credentials"
start --force-recreate
expect 200 /v1/login --json "$credentials"
expect 409 /v1/register --json "$credentials"

compose stop server
compose run --rm -T server backup /data/server /data/backup-001
compose run --rm -T --entrypoint tar server -C /data/backup-001 -czf - . |
    compose run --rm -T --entrypoint sh server -ec 'mkdir /data/import-001 && tar -C /data/import-001 -xzf -'
compose run --rm -T server restore /data/import-001 /data/restored-001
export DAYPLIFY_DATA_DIR=/data/restored-001
start
expect 403 /v1/register --json "$credentials"
expect 200 /v1/login --json "$credentials"
expect 200 /v1/login --json "$managed"
echo "PASS Docker bootstrap, administration, persistence and recovery"
