#!/bin/bash
# Embala o mac/dist/Nebula.app (do empacotar.sh) em mac/dist/Nebula-Nativo-mac-arm64.dmg, com o atalho de Aplicativos ao lado.
# Dentro do .dmg ele se chama "Nebula Nativo", para não trocar o Nebula do Electron de quem já o tem.
set -euo pipefail
cd "$(dirname "$0")/dist"

PASTA=$(mktemp -d)
ditto Nebula.app "$PASTA/Nebula Nativo.app"
ln -s /Applications "$PASTA/Applications"
hdiutil create -volname "Nebula Nativo" -srcfolder "$PASTA" -format UDZO -ov Nebula-Nativo-mac-arm64.dmg
echo "Pronto: mac/dist/Nebula-Nativo-mac-arm64.dmg"
