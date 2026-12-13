#!/usr/bin/env bash
# Use a private session bus and throwaway keyring, even on a developer desktop.
set -euo pipefail
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
export HOME="$root" XDG_RUNTIME_DIR="$root/run" XDG_DATA_HOME="$root/data" XDG_CONFIG_HOME="$root/config"
export SIDEBAND_TEST_PROFILE="$root/profile.json"
mkdir -m 700 "$XDG_RUNTIME_DIR"
unset GNOME_KEYRING_CONTROL SSH_AUTH_SOCK
gnome-keyring-daemon --version
cargo test --locked -p socialspeak-desktop --lib --no-run
GSETTINGS_BACKEND=memory GTK_USE_PORTAL=0 timeout 120 xvfb-run -a cargo test --locked -p socialspeak-desktop --lib linux_backup_cancel_native_pickers -- --ignored
DBUS_SESSION_BUS_ADDRESS="unix:path=$root/no-bus" cargo test --locked -p socialspeak-desktop --lib linux_profile_no_provider -- --ignored
dbus-run-session -- bash -eu -c '
  printf %s test-only | gnome-keyring-daemon --unlock --components=secrets
  cargo test --locked -p socialspeak-desktop --lib linux_profile_create -- --ignored
  cargo test --locked -p socialspeak-desktop --lib restore_and_export_the_interoperability_fixture_with_system_credentials -- --ignored
  timeout 120 cargo test --locked -p socialspeak-desktop --lib two_desktop_installations_pair_and_enroll_as_the_same_server_member -- --ignored
  gdbus call --session --dest org.freedesktop.secrets --object-path /org/freedesktop/secrets --method org.freedesktop.Secret.Service.Lock "[\"/org/freedesktop/secrets/collection/login\"]"
  cargo test --locked -p socialspeak-desktop --lib linux_profile_locked_provider -- --ignored
'
# Simulate logging back into the same home with an unlocked login keyring.
export XDG_RUNTIME_DIR="$root/retry"
mkdir -m 700 "$XDG_RUNTIME_DIR"
dbus-run-session -- bash -eu -c '
  printf %s test-only | gnome-keyring-daemon --unlock --components=secrets
  cargo test --locked -p socialspeak-desktop --lib linux_profile_reopen -- --ignored
'
