#!/bin/sh
# Says something in a Sideband channel: ./say.sh "Pizza is ready."
# Escape what JSON can't hold as it is.
words=$(printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g')
curl --fail-with-body --silent --show-error --max-time 10 \
  ${SIDEBAND_CERTIFICATE:+--cacert "$SIDEBAND_CERTIFICATE"} \
  --header "Content-Type: application/json" \
  --data "{\"username\": \"Oven\", \"content\": \"$words\"}" \
  "$SIDEBAND_WEBHOOK"
