#!/usr/bin/env bash
# Run upgrade-server.sh against real containers: from a published server image
# to one built from this checkout, and through the ways an upgrade can fail.
#
# UPGRADE_TEST_NEW is the image built from this checkout (deploy/smoke.sh
# leaves socialspeak:smoke). UPGRADE_TEST_OLD must be an older version.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
new_image="${UPGRADE_TEST_NEW:-socialspeak:smoke}"
old_image="${UPGRADE_TEST_OLD:-ghcr.io/tommyri/sideband-server:0.1.4-alpha.9}"
port="${UPGRADE_TEST_PORT:-4455}"
# Nothing listens there, so pulls fail at once and the local images are used.
export SIDEBAND_IMAGE_REPO=localhost:1/sideband-upgrade-test
project=sideband-upgrade-test

work="$(mktemp -d)"
files=(-f "$work/docker-compose.yml" -f "$work/ports.yml")
service=""
compose() { docker compose -p "$project" "${files[@]}" "$@"; }
cleanup() {
  compose down -v --remove-orphans >/dev/null 2>&1 || true
  docker images --format '{{ .Repository }}:{{ .Tag }}' "$SIDEBAND_IMAGE_REPO" | xargs -r docker rmi >/dev/null 2>&1 || true
  rm -rf "$work"
}
trap cleanup EXIT

fail() {
  echo "FAILED: $*" >&2
  cat "$work/out" >&2 || true
  tail -n 40 "$work"/backups/*/upgrade.log >&2 || true
  exit 1
}
upgrade() { bash "$here/upgrade-server.sh" --yes --project "$project" --backup-dir "$work/backups" --timeout 60 "$@" >"$work/out" 2>&1; }
data() {
  docker run --rm --network none --user 65532:65532 \
    --volumes-from "$(compose ps -aq "$service")" alpine:3.22 sh -c "$1"
}
# The server answers, runs this version, and still has its data.
expect_server() {
  local running
  running="$(compose exec -T "$service" /ss-server --version)" || fail "the server isn't running"
  [[ "$running" == *" $1" ]] || fail "expected $1, but $running runs"
  compose exec -T "$service" /ss-server conn list --data-dir /data >/dev/null || fail "the server doesn't answer"
  [[ "$(data 'cat /data/attachments/marker; cat /data/tls/identity.json | sha256sum')" == "$before" ]] || fail "the data changed"
  if [[ -f "$work/compose.yaml" ]]; then
    cmp <(own_compose "$1") "$work/compose.yaml" || fail "compose.yaml should only differ in the version, $1"
    [[ ! -e "$work/.env" ]] || fail "it made a .env file that nothing reads"
    return
  fi
  grep -qx 'SIDEBAND_GIFBOX_API_KEY=kept' "$work/.env" || fail ".env lost a line"
  grep -qx "SIDEBAND_IMAGE=$SIDEBAND_IMAGE_REPO:$1" "$work/.env" || fail ".env doesn't name $1"
}

docker image inspect "$old_image" >/dev/null 2>&1 || docker pull -q "$old_image"
old="$(docker run --rm "$old_image" --version | awk '{ print $2 }')"
new="$(docker run --rm "$new_image" --version | awk '{ print $2 }')"
docker tag "$old_image" "$SIDEBAND_IMAGE_REPO:$old"
docker tag "$new_image" "$SIDEBAND_IMAGE_REPO:$new"
# A version that damages the data and then exits, and one that never answers.
for bad in "9.9.8:sleep 600" "9.9.9:exit 1"; do
  docker build -q -t "$SIDEBAND_IMAGE_REPO:${bad%%:*}" - >/dev/null <<DOCKER
FROM alpine:3.22
RUN printf '%s\n' '#!/bin/sh' '[ "\$1" != --version ] || { echo ss-server ${bad%%:*}; exit; }' '[ "\$1" = run ] || exit 1' 'echo broken >/data/socialspeak.db; rm -rf /data/attachments; touch /data/junk' '${bad#*:}' >/ss-server && chmod 755 /ss-server
ENTRYPOINT ["/ss-server"]
DOCKER
done

# Prints an operator's own Compose file: other names, the version written in it,
# and a second program that must be left alone.
own_compose() {
  cat <<YAML
name: my-own-name
services:
  voice:
    image: "$SIDEBAND_IMAGE_REPO:$1" # the version
    restart: unless-stopped
    command: ["run", "--data-dir", "/data"]
    environment:
      SS_INTERNAL_BIND: 0.0.0.0:9101
    ports:
      - "127.0.0.1:$port:443/udp"
      - "127.0.0.1:$port:443/tcp"
    volumes:
      - ${2:-voice-data}:/data
  other:
    image: alpine:3.22
    command: ["sleep", "600"]
    init: true
volumes:
  voice-data:
  wrong-data:
YAML
}

cp "$here/docker-compose.yml" "$work/"
service="$(docker compose -f "$work/docker-compose.yml" config --services)"
# The lower limit is for sandboxes that don't allow raising it; smoke.sh
# checks the shipped one.
cat >"$work/ports.yml" <<YAML
services:
  $service:
    ulimits: { nofile: 4096 }
    ports: !override
      - "127.0.0.1:$port:443/udp"
      - "127.0.0.1:$port:443/tcp"
YAML
# No newline at the end, as an editor may leave it.
printf 'SIDEBAND_IMAGE=%s\nSIDEBAND_GIFBOX_API_KEY=kept' "$SIDEBAND_IMAGE_REPO:$old" >"$work/.env"
compose up -d --wait --wait-timeout 90 >"$work/out" 2>&1 || fail "the old server didn't start"
data 'mkdir -p /data/attachments && echo marker >/data/attachments/marker'
before="$(data 'cat /data/attachments/marker; cat /data/tls/identity.json | sha256sum')"

echo "refuses to drop a setting that isn't in .env"
cp "$work/.env" "$work/env.saved"
echo "SIDEBAND_IMAGE=$SIDEBAND_IMAGE_REPO:$old" >"$work/.env"
! upgrade "$new" || fail "it went ahead"
grep -q 'SIDEBAND_GIFBOX_API_KEY' "$work/out" || fail "it didn't say which setting"
cp "$work/env.saved" "$work/.env"

echo "starts the old server again when the backup fails"
mkdir "$work/bin"
cat >"$work/bin/docker" <<SH
#!/bin/sh
case "\$*" in *'tar -cf'*) exit 1 ;; esac
exec "$(command -v docker)" "\$@"
SH
chmod +x "$work/bin/docker"
! PATH="$work/bin:$PATH" upgrade "$new" || fail "it went ahead"
sleep 3
running="$(compose exec -T "$service" /ss-server --version)" || fail "the server is down"
[[ "$running" == *" $old" ]] || fail "$running runs"

echo "puts everything back when the new version exits"
! upgrade 9.9.9 || fail "it reported success"
expect_server "$old"
[[ -z "$(data 'ls /data/junk 2>/dev/null || true')" ]] || fail "files from the failed version are left"

echo "puts everything back when it is interrupted"
bash "$here/upgrade-server.sh" --yes --project "$project" --backup-dir "$work/backups" 9.9.8 >"$work/out" 2>&1 &
pid=$!
for _ in {1..60}; do
  [[ "$(docker inspect -f '{{ .Config.Image }} {{ .State.Running }}' "$(compose ps -aq "$service")" 2>/dev/null)" != *":9.9.8 true" ]] || break
  sleep 0.5
done
kill -HUP "$pid"
! wait "$pid" || fail "it reported success"
expect_server "$old"

echo "upgrades $old to $new"
upgrade "$new" || fail "the upgrade failed"
expect_server "$new"
backup="$(sed -n 's/^Backup: //p' "$work/out")"
[[ "$(stat -c %a "$backup/data.tar")" == 600 ]] || fail "others can read the backup"

echo "doesn't go to an older version without a backup"
! upgrade "$old" || fail "it went ahead"
upgrade "$new" || fail "upgrading to the same version isn't an error"
expect_server "$new"

echo "restores the backup"
upgrade --restore "$backup" || fail "the restore failed"
expect_server "$old"

echo "handles a Compose file with its own names and the version written in it"
compose down -v >/dev/null 2>&1
rm "$work/.env" "$work/docker-compose.yml" "$work/ports.yml"
files=(-f "$work/compose.yaml")
service=voice
own_compose "$old" >"$work/compose.yaml"
compose up -d >"$work/out" 2>&1 || fail "the old server didn't start"
for _ in {1..60}; do
  ! compose exec -T "$service" /ss-server conn list --data-dir /data >/dev/null 2>&1 || break
  sleep 0.5
done
data 'mkdir -p /data/attachments && echo own >/data/attachments/marker'
before="$(data 'cat /data/attachments/marker; cat /data/tls/identity.json | sha256sum')"
other="$(docker inspect -f '{{ .Id }} {{ .State.StartedAt }}' "$(compose ps -q other)")"

own_compose "$old" wrong-data >"$work/compose.yaml"
! upgrade "$new" || fail "it went ahead with an empty volume"
grep -q 'wrong-data' "$work/out" || fail "it didn't say which volume"
own_compose "$old" >"$work/compose.yaml"

! upgrade 9.9.9 || fail "it reported success"
expect_server "$old"
# As when someone changes the version by hand first.
own_compose "$new" >"$work/compose.yaml"
upgrade "$new" || fail "the upgrade failed"
expect_server "$new"
! grep -q '^Note:' "$work/out" || fail "a changed version counts as changed settings"
upgrade --restore "$(sed -n 's/^Backup: //p' "$work/out")" || fail "the restore failed"
expect_server "$old"
[[ "$(docker inspect -f '{{ .Id }} {{ .State.StartedAt }}' "$(compose ps -q other)")" == "$other" ]] || fail "it touched the other program"

echo "all passed"
