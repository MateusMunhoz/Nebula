#!/bin/bash
# Abre o mac/dist/Nebula.app por 20 s: se ele fechar sozinho nesse tempo, o teste falha e mostra o motivo.
set -uo pipefail
cd "$(dirname "$0")/dist"

SAIDA=$(mktemp)
./Nebula.app/Contents/MacOS/Nebula >"$SAIDA" 2>&1 &
APP=$!
for _ in $(seq 1 20); do
  sleep 1
  if ! kill -0 "$APP" 2>/dev/null; then
    wait "$APP"
    echo "O app fechou sozinho (código $?):" >&2
    tail -60 "$SAIDA" >&2
    exit 1
  fi
done
kill "$APP"
wait "$APP" 2>/dev/null
tail -20 "$SAIDA"
echo "O app abriu e ficou de pé por 20 s."
