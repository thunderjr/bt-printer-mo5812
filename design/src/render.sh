#!/bin/sh
# render.sh <screen.jsx> <x> <y> [replace_id] — renders prelude+screen into the open print-studio doc
cd "$(dirname "$0")"
jsx="$(cat prelude.jsx "$1")"
args=$(jq -n --arg jsx "$jsx" --argjson x "$2" --argjson y "$3" --arg r "${4:-}" '{jsx:$jsx,x:$x,y:$y} + (if $r=="" then {} else {replace_id:$r} end)')
cd "${TMPDIR:-/tmp}" && bunx @open-pencil/cli tool call render --document-id tab-2 --args "$args"
