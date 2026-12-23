#!/bin/bash
# Monta o Nebula.app do app nativo para o Mac (Apple Silicon), a partir do código desta pasta.
#   ./mac/empacotar.sh            compila em release e monta mac/dist/Nebula.app
#   ./mac/empacotar.sh --abrir    e já abre o app
# Precisa: Rust (rustup) e as ferramentas do Xcode (xcode-select --install). Roda só no Mac.
set -euo pipefail
cd "$(dirname "$0")/.."

[ "$(uname)" = "Darwin" ] || { echo "Isto roda só no Mac." >&2; exit 1; }

VERSAO=$(sed -n '/\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
echo "Compilando o Nebula nativo $VERSAO (release)…"
cargo build --release -p nebula-iced

APP=mac/dist/Nebula.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/nebula-iced "$APP/Contents/MacOS/Nebula"
sed "s/__VERSAO__/$VERSAO/g" mac/Info.plist > "$APP/Contents/Info.plist"

# O ícone: o mesmo PNG do app, em todos os tamanhos que o Mac pede
ICONES=$(mktemp -d)/Nebula.iconset
mkdir -p "$ICONES"
for t in 16 32 128 256 512; do
  sips -z $t $t crates/nebula-iced/recursos/icone.png --out "$ICONES/icon_${t}x${t}.png" >/dev/null
  sips -z $((t * 2)) $((t * 2)) crates/nebula-iced/recursos/icone.png --out "$ICONES/icon_${t}x${t}@2x.png" >/dev/null
done
iconutil -c icns "$ICONES" -o "$APP/Contents/Resources/Nebula.icns" || echo "Aviso: o ícone não entrou."

# Assinatura local (sem conta da Apple): o Mac de Apple Silicon só abre app assinado
codesign --force --deep --sign - "$APP"
echo "Pronto: $APP"

if [ "${1:-}" = "--abrir" ]; then
  open "$APP"
fi
