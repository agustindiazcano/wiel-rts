#!/bin/sh
# Builds one model and looks at it with vgpu:  tools/blender-lab/run.sh human FOLDER [options of view.mjs]
# BLENDER is the program (5.x); by default, the portable one of the author's PC.
cd "$(dirname "$0")/../.." || exit 1
: "${BLENDER:=$LOCALAPPDATA/Programs/Blender/blender-5.3.1-windows-x64/blender.exe}"
name=$1 dir=$2
shift 2
"$BLENDER" -b --factory-startup -P "tools/blender-lab/$name.py" -- "$dir" 2>&1 | grep -v '^$\|^Blender \|quit$'
[ -f "$dir/$name.glb" ] && node tools/vgpu-lab/view.mjs "$dir/$name.glb" "$dir/$name.png" "$@"
