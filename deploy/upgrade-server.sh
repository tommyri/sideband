#!/usr/bin/env bash
# Upgrade a Sideband server that runs with Docker Compose.
#
#   bash upgrade-server.sh                  upgrade to the newest release
#   bash upgrade-server.sh 0.1.4-alpha.10   upgrade to this version
#   bash upgrade-server.sh --restore DIR    put a backup from this script back
#
# See usage() below and "Upgrade" in deploy/README.md. The script finds the
# running server by its image and the labels Compose puts on its container, so it
# works from any folder and with your own Compose file. Everything is in functions and
# main runs on the last line, so a half-downloaded copy does nothing.
set -euo pipefail

image_repo="${SIDEBAND_IMAGE_REPO:-ghcr.io/tommyri/sideband-server}"
releases_url="https://api.github.com/repos/tommyri/sideband/releases?per_page=30"
helper_image="alpine:3.22"

usage() {
  cat <<'TEXT'
Usage: upgrade-server.sh [options] [VERSION]
       upgrade-server.sh [options] --restore BACKUP_FOLDER

Without VERSION, upgrades to the newest release, alphas included.
The server is stopped while its data is copied. If the new version doesn't
start, the old version and its data are put back.

  --yes              don't ask before stopping the server
  --backup-dir DIR   where backups go (default: ~/sideband-backups)
  --timeout SECONDS  how long the new version may take to start (default: 600)
  --project NAME     which Compose project, when several run Sideband
  --restore FOLDER   put back the data and version saved in this folder.
                     The current data is saved to a new backup first.
  --help
TEXT
}

# Output must never stop the script: the terminal may be gone (a dropped SSH
# connection) while an upgrade is being undone.
say() { printf '%s\n' "$*" 2>/dev/null || true; }
warn() { printf '%s\n' "$*" >&2 2>/dev/null || true; }
die() {
  warn "Error: $*"
  exit 1
}

confirm() {
  [[ "$assume_yes" == 1 ]] && return
  [[ -t 0 ]] || die "nobody is here to confirm. Run it in a terminal, or add --yes."
  local answer
  read -r -p "$1 [y/N] " answer
  [[ "$answer" == [yY] || "$answer" == [yY][eE][sS] ]] || die "stopped; nothing was changed."
}

label() { docker inspect -f "{{ index .Config.Labels \"$2\" }}" "$1"; }

# "ghcr.io/tommyri/sideband-server:0.1.3@sha256:..." -> without tag and digest
repo_of() {
  local name="${1%%@*}"
  [[ "${name##*/}" != *:* ]] || name="${name%:*}"
  printf '%s\n' "$name"
}

# Sets container, service, compose, compose_files, env_file, old_image,
# old_version. Containers of other programs are only looked at.
find_server() {
  local filters=(--filter "label=com.docker.compose.service"
    --filter "label=com.docker.compose.oneoff=False")
  [[ -z "$project" ]] || filters+=(--filter "label=com.docker.compose.project=$project")
  local all id found=()
  all="$(docker ps -aq "${filters[@]}")" || die "can't talk to Docker. Try again with sudo."
  for id in $all; do
    [[ "$(repo_of "$(docker inspect -f '{{ .Config.Image }}' "$id")")" != "$image_repo" ]] || found+=("$id")
  done
  ((${#found[@]})) || die "found no container with the image $image_repo that Docker Compose started. For a systemd install, follow deploy/README.md."
  if ((${#found[@]} > 1)); then
    warn "Compose projects with a Sideband server:"
    for id in "${found[@]}"; do warn "  $(label "$id" com.docker.compose.project)"; done
    die "choose one with --project NAME."
  fi
  container="${found[0]}"
  service="$(label "$container" com.docker.compose.service)"

  local dir files file
  dir="$(label "$container" com.docker.compose.project.working_dir)"
  files="$(label "$container" com.docker.compose.project.config_files)"
  project="$(label "$container" com.docker.compose.project)"
  env_file="$(label "$container" com.docker.compose.project.environment_file)"
  [[ "$env_file" != *,* ]] || die "the server was started with more than one --env-file, which this script doesn't handle."
  [[ -n "$env_file" ]] || env_file="$dir/.env"
  compose=(docker compose --project-directory "$dir" -p "$project")
  [[ ! -f "$env_file" ]] || compose+=(--env-file "$env_file")
  IFS=, read -r -a compose_files <<<"$files"
  for file in "${compose_files[@]}"; do
    [[ -f "$file" ]] || die "the server was started from $file, which isn't there now."
    compose+=(-f "$file")
  done

  old_image="$(docker inspect -f '{{ .Config.Image }}' "$container")"
  old_version="$(image_version "$(docker inspect -f '{{ .Image }}' "$container")")"
}

# "ss-server 0.1.4-alpha.9" -> "0.1.4-alpha.9"
image_version() {
  docker run --rm --network none "$1" --version 2>/dev/null | awk 'NR == 1 { print $2 }' || true
}

newest_release() {
  local body
  if command -v curl >/dev/null; then
    body="$(curl -fsSL "$releases_url")" || body=""
  else
    body="$(wget -qO- "$releases_url")" || body=""
  fi
  # Desktop releases are tagged vX.Y.Z; their servers use the same version.
  grep -oE '"tag_name": *"v[0-9][^"]*"' <<<"$body" | sed -E 's/.*"v([^"]*)"/\1/' |
    sed 's/-/~/' | sort -V | tail -n 1 | sed 's/~/-/'
}

# True when $1 is older than $2. "~" makes sort put 0.1.4-alpha.9 before 0.1.4.
older() {
  local a="${1/-/\~}" b="${2/-/\~}"
  [[ "$a" != "$b" && "$(printf '%s\n%s\n' "$a" "$b" | sort -V | head -n 1)" == "$a" ]]
}

# Prints "volume NAME" or "bind PATH" for what Compose would mount at /data.
planned_data() {
  awk '
    /^[^ ]/ { section = $1; key = "" }
    section == "services:" && /^ +- type: / { type = $3; source = "" }
    section == "services:" && /^ +source: / { sub(/^ +source: /, ""); source = $0 }
    section == "services:" && /^ +target: \/data$/ { found_type = type; found = source }
    section == "volumes:" && /^  [^ ].*:$/ { key = $1; sub(/:$/, "", key) }
    section == "volumes:" && /^    name: / { sub(/^    name: /, ""); names[key] = $0 }
    END { print found_type, (found_type == "volume" ? names[found] : found) }
  ' <<<"$1"
}

image_line='^([[:space:]]*image:[[:space:]]*["'"'"']?)'"${image_repo//./\\.}"'([:@][^[:space:]"'"'"'#]*)?(["'"'"']?[[:space:]]*(#.*)?)$'

# The hash Compose gives the service with image $1.
planned_hash() {
  if [[ -z "$image_file" ]]; then
    SIDEBAND_IMAGE="$1" "${compose[@]}" config --hash "$service" | awk '{ print $2 }'
    return
  fi
  local args=() file
  for file in "${compose[@]}"; do
    [[ "$file" != "$image_file" ]] || file=-
    args+=("$file")
  done
  with_image "$1" "$image_file" | "${args[@]}" config --hash "$service" | awk '{ print $2 }'
}

# Prints Compose file $2 with its Sideband image replaced by $1.
with_image() { sed -E "s|$image_line|\\1$1\\3|" "$2"; }

# Refuse before the server stops if Compose wouldn't start what we expect.
# Sets image_file when the version is written in a Compose file, or leaves it
# empty when the .env file decides.
check_compose() {
  local target="$1" images config line name file hash
  image_file=""
  images="$(SIDEBAND_IMAGE="$target-probe" "${compose[@]}" config --images "$service")" ||
    die "Docker Compose can't read the server's configuration."
  if ! grep -qxF "$target-probe" <<<"$images"; then
    for file in "${compose_files[@]}"; do
      case "$(grep -cE "$image_line" "$file" || true)" in
        0) ;;
        1)
          [[ -z "$image_file" ]] || die "both $image_file and $file name the image. Keep it in one of them."
          image_file="$file"
          ;;
        *) die "$file names the image $image_repo more than once." ;;
      esac
    done
    [[ -n "$image_file" ]] || die "found no line with image: $image_repo in ${compose_files[*]}."
    [[ -w "$image_file" ]] || die "can't write to $image_file. Try again with sudo."
  fi

  config="$(SIDEBAND_IMAGE="$target" "${compose[@]}" config "$service")"
  # With another volume the new server would start empty.
  local now planned
  now="$(docker inspect -f '{{ range .Mounts }}{{ if eq .Destination "/data" }}{{ .Type }} {{ if eq .Type "volume" }}{{ .Name }}{{ else }}{{ .Source }}{{ end }}{{ end }}{{ end }}' "$container")"
  [[ -n "$now" ]] || die "the server doesn't keep its data in a volume or folder at /data."
  planned="$(planned_data "$config")"
  [[ "$now" == "$planned" ]] ||
    die "the running server has its data in \"$now\", but the Compose file now says \"$planned\". Correct the Compose file first."

  # A setting exported in the shell for the first start isn't in the .env file,
  # and recreating the container from here would silently drop it.
  config="$(SIDEBAND_IMAGE="$target" "${compose[@]}" config "$service")"
  while IFS= read -r line; do
    name="${line%%=*}"
    [[ -n "$name" && -n "${line#*=}" ]] || continue
    if grep -qxE "[[:space:]]+$name: \"\"" <<<"$config"; then
      die "the running server has $name set, but $env_file doesn't. Add it there first, or the upgrade would drop it."
    fi
  done < <(docker inspect -f '{{ range .Config.Env }}{{ println . }}{{ end }}' "$container")

  # Same settings apart from the image? A newer Docker Compose can also change
  # the hash, so this is only a notice.
  hash="$(planned_hash "$old_image")"
  if [[ "$hash" != "$(label "$container" com.docker.compose.config-hash)" ]]; then
    say "Note: the Compose settings seem to have changed since the server was started. Those changes take effect too."
  fi
}

# Runs a shell command in a container that has the server's data at /data.
in_data() {
  docker run --rm -i --network none --user 65532:65532 \
    --volumes-from "$container" "$helper_image" sh -c "$1"
}

check_space() {
  local need free
  need="$(in_data 'du -sk /data 2>/dev/null | cut -f1' </dev/null)" || need=""
  free="$(df -Pk "$backup_root" | awk 'NR == 2 { print $4 }')"
  [[ "$need" =~ ^[0-9]+$ ]] || die "can't read the server's data."
  say "Data to back up: $((need / 1024 + 1)) MiB. Free in $backup_root: $((free / 1024)) MiB."
  # Leave room for the migration too, which may be on the same disk.
  ((free > need + need / 10 + 102400)) || die "not enough free space for a backup."
}

# Saves everything in /data except the preview image cache. The server must be
# stopped. Restoring needs nothing but this folder and the image.
save_backup() {
  local dir="$1" image="$2"
  in_data 'cd /data && exec tar -cf - --exclude ./thumbnails --exclude ./lost+found .' \
    </dev/null >"$dir/data.tar.partial" || return 1
  tar -tf "$dir/data.tar.partial" >"$dir/files.txt" || return 1
  grep -qE '^\./[^/]+\.db$' "$dir/files.txt" || {
    warn "The backup has no database in it."
    return 1
  }
  rm -f "$dir/files.txt"
  printf '%s\n' "$image" >"$dir/image" || return 1
  sync
  mv "$dir/data.tar.partial" "$dir/data.tar"
}

put_back_data() {
  in_data 'cd /data && find . -mindepth 1 -maxdepth 1 ! -name lost+found -exec rm -rf {} + && exec tar -xf -' \
    <"$1/data.tar"
}

# Rewrites one line and keeps the file's owner, permissions and other lines.
set_image() {
  local tmp
  tmp="$(mktemp)"
  if [[ -n "$image_file" ]]; then
    with_image "$1" "$image_file" >"$tmp"
    cat "$tmp" >"$image_file"
    rm -f "$tmp"
    # Without the 0, bash returns the failure that led to finish.
    return 0
  fi
  if [[ -f "$env_file" ]]; then
    grep -vE '^[[:space:]]*(export[[:space:]]+)?SIDEBAND_IMAGE[[:space:]]*=' "$env_file" >"$tmp" || true
    [[ ! -s "$tmp" || -z "$(tail -c 1 "$tmp")" ]] || echo >>"$tmp"
  else
    # Whoever owns the folder must still be able to run Compose after sudo.
    : >"$env_file"
    chmod 0644 "$env_file"
    chown --reference="$(dirname "$env_file")" "$env_file" 2>/dev/null || true
    compose+=(--env-file "$env_file")
  fi
  echo "SIDEBAND_IMAGE=$1" >>"$tmp"
  cat "$tmp" >"$env_file"
  rm -f "$tmp"
}

# Starts the image that set_image chose and waits until the server answers. Asks the
# server itself, so it also works for Compose files without a healthcheck.
start_and_wait() {
  local expected="$1" id deadline=$((SECONDS + timeout))
  "${compose[@]}" up -d --no-deps --pull never "$service" >>"$log" 2>&1 || return 1
  id="$("${compose[@]}" ps -aq "$service")"
  [[ "$(docker inspect -f '{{ .Config.Image }}' "$id")" == "$expected" ]] || return 1
  while ((SECONDS < deadline)); do
    if docker exec "$id" /ss-server conn list --data-dir /data >/dev/null 2>&1; then
      return 0
    fi
    # Compose restarts a server that exits; a few restarts mean it won't work.
    (($(docker inspect -f '{{ .RestartCount }}' "$id") < 3)) || break
    sleep 1
  done
  docker logs --tail 200 "$id" >>"$log" 2>&1 || true
  return 1
}

# Runs on every exit. "phase" says what has been done to the server so far.
finish() {
  local status=$?
  trap - EXIT
  trap '' HUP INT TERM PIPE
  set +e
  case "$phase" in
    stopped)
      warn "The data wasn't changed. Starting the server again."
      docker start "$container" >>"$log" 2>&1 || warn "It didn't start. See: docker logs $container"
      ;;
    changed)
      warn "Putting back $undo_image and the data from before."
      # Compose may have replaced the container already.
      "${compose[@]}" up --no-start --no-deps --pull never "$service" >>"$log" 2>&1
      container="$("${compose[@]}" ps -aq "$service")"
      docker stop -t 30 "$container" >>"$log" 2>&1
      if put_back_data "$backup" 2>>"$log" && set_image "$undo_image" && start_and_wait "$undo_image"; then
        warn "The server runs as before. Details: $log"
      else
        warn "That didn't work, and the server may be down. Your data is safe in $backup/data.tar."
        warn "Details: $log. To try again: bash $0 --restore $backup"
      fi
      ;;
  esac
  exit "$status"
}

# Stop, back up, change, start. $1 is the image to run, $2 a backup folder to
# restore or empty.
switch_to() {
  local target="$1" restore="$2"
  backup="$backup_root/$(date +%Y-%m-%d-%H%M%S)-${old_version:-unknown}"
  mkdir "$backup"
  log="$backup/upgrade.log"
  : >"$log"
  trap finish EXIT
  trap 'exit 1' HUP INT TERM

  say "Stopping the server."
  phase=stopped
  docker stop -t 30 "$container" >>"$log" 2>&1
  say "Backing up to $backup"
  save_backup "$backup" "$undo_image" || die "the backup failed."

  phase=changed
  [[ -z "$restore" ]] || put_back_data "$restore" || die "couldn't put the data back."
  set_image "$target"
  say "Starting $target. A big database can take a while."
  start_and_wait "$target" || {
    warn "The last lines from the server:"
    tail -n 15 "$log" >&2 || true
    die "$target didn't start."
  }
  phase=finished
}

main() {
  assume_yes=0 project="" timeout=600 phase=idle
  backup_root="${HOME:-/root}/sideband-backups"
  local version="" restore="" target
  while (($#)); do
    case "$1" in
      --yes | -y) assume_yes=1 ;;
      --backup-dir | --timeout | --project | --restore)
        [[ -n "${2:-}" ]] || die "$1 needs a value."
        case "$1" in
          --backup-dir) backup_root="$2" ;;
          --timeout) timeout="$2" ;;
          --project) project="$2" ;;
          --restore) restore="$2" ;;
        esac
        shift
        ;;
      --help | -h)
        usage
        return
        ;;
      -*) die "unknown option $1. See --help." ;;
      *)
        [[ -z "$version" ]] || die "give one version."
        version="${1#v}"
        ;;
    esac
    shift
  done
  [[ "$timeout" =~ ^[1-9][0-9]*$ ]] || die "--timeout needs a number of seconds."
  [[ -z "$version" || -z "$restore" ]] || die "--restore uses the version in the backup; leave the version out."
  [[ -z "$version" || "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] ||
    die "$version isn't a version, such as 0.1.4-alpha.10."

  # An exported value would win over the .env file.
  unset SIDEBAND_IMAGE
  command -v docker >/dev/null || die "Docker isn't installed here."
  docker compose version >/dev/null 2>&1 || die "Docker Compose v2 isn't installed here."
  find_server

  # A moving tag would later mean another version, so note the exact image.
  undo_image="$old_image"
  if [[ "$old_image" == *:latest || "${old_image##*/}" != *[:@]* ]]; then
    undo_image="$(docker image inspect -f '{{ if .RepoDigests }}{{ index .RepoDigests 0 }}{{ end }}' \
      "$(docker inspect -f '{{ .Image }}' "$container")")"
    [[ -n "$undo_image" ]] || undo_image="$old_image"
  fi

  if [[ -n "$restore" ]]; then
    [[ -f "$restore/data.tar" && -f "$restore/image" ]] || die "$restore isn't a backup from this script."
    tar -tf "$restore/data.tar" 2>/dev/null | grep -E '^\./[^/]+\.db$' >/dev/null || die "$restore/data.tar is damaged."
    target="$(<"$restore/image")"
  else
    if [[ -z "$version" ]]; then
      version="$(newest_release)" || version=""
      [[ -n "$version" ]] || die "couldn't look up the newest release. Give a version, such as 0.1.4-alpha.10."
    fi
    target="$image_repo:$version"
    if [[ "$old_version" == "$version" ]]; then
      say "The server already runs $version."
      return
    fi
    [[ -n "$old_version" ]] || die "can't tell which version runs now."
    ! older "$version" "$old_version" ||
      die "$version is older than $old_version, and an older server can't read newer data. Use --restore with a backup."
  fi

  check_compose "$target"
  say "Compose project: $project"
  say "Now:   $old_image (${old_version:-unknown version})"
  say "After: $target"
  say "This changes the version in ${image_file:-$env_file}."

  # Everything that needs the network happens while the server still runs.
  local image
  for image in "$target" "$helper_image"; do
    docker pull -q "$image" >/dev/null || docker image inspect "$image" >/dev/null 2>&1 ||
      die "couldn't download $image."
  done

  # Backups hold private messages.
  umask 077
  mkdir -p "$backup_root"
  backup_root="$(cd "$backup_root" && pwd)"
  exec 9>"$backup_root/.lock"
  flock -n 9 || die "another upgrade is running."
  check_space

  if [[ -n "$restore" ]]; then
    confirm "Replace the server's data with $restore? Anything newer is only kept in a new backup."
  else
    confirm "Stop the server, back it up and upgrade it? Anyone in voice is cut off."
  fi
  switch_to "$target" "$restore"

  say "Done. The server runs $(image_version "$target")."
  say "Backup: $backup"
  say "To go back: bash $0 --restore $backup"
}

main "$@"
