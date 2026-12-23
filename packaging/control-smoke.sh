#!/usr/bin/env bash
# Smoke test of the control port (docs/control-protocol.md): draws a shape, then opens each panel
# and saves a screenshot of the real window. The app must already run with `--control <port>`.
# Usage: packaging/control-smoke.sh <port> <dir for the PNGs>
set -euo pipefail
port=${1:?usage: control-smoke.sh <port> <dir>}
dir=${2:?usage: control-smoke.sh <port> <dir>}
mkdir -p "$dir"
dir=$(cd "$dir" && pwd)
# The path goes into JSON as it is.
case $dir in *[\"\\]*) echo "the folder's name can't hold a quote or a backslash" >&2; exit 1 ;; esac

exec 3<>"/dev/tcp/127.0.0.1/$port"
send() { # method params
    printf '{"id":1,"method":"%s","params":%s}\n' "$1" "$2" >&3
    local reply
    IFS= read -r -t 90 reply <&3 || { echo "no reply to $1" >&2; exit 1; }
    case $reply in *'"ok":true'*) ;; *) echo "$1 $2: $reply" >&2; exit 1 ;; esac
}
command() { send engine.execute "{\"command\":\"$1\",\"params\":$2}"; }

command file.new '{}'
command shape.rectangle '{"x":100,"y":100,"width":200,"height":120}'
for panel in properties layers libraries color colorGuide swatches brushes symbols patternOptions \
    stroke gradient transparency appearance graphicStyles artboards transform align pathfinder \
    blend character paragraph glyphs charStyles openType paraStyles tabs history actions info \
    docInfo navigator screenPrint separations imageTrace magicWand flattenerPreview attributes \
    svgInteractivity colorThemes links assetExport cssProperties variables; do
    command window.panel "{\"panel\":\"$panel\"}"
    send ui.screenshot "{\"path\":\"$dir/$panel.png\"}"
    echo "$panel"
done
