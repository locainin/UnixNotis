#!/usr/bin/env bash
set -euo pipefail

# Build from canonical assets so the sample does not fork the stock theme
repo_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
output=${1:-"$repo_root/presets/showcase.unixnotis"}
ctl=${NOTICENTERCTL:-noticenterctl}
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT

# An isolated XDG root keeps export independent from the installed configuration
config_root="$stage/unixnotis"
mkdir -p -- "$config_root/assets" "$config_root/scripts"
for layer in panel popup widgets media; do
  cp -- "$repo_root/crates/unixnotis-core/assets/$layer.css" "$config_root/$layer.css"
done
cp -- "$repo_root"/crates/unixnotis-core/assets/scripts/unixnotis-blue-light-* "$config_root/scripts/"
cp -- "$repo_root/presets/showcase/config.toml" "$config_root/config.toml"
cp -- "$repo_root/presets/showcase/showcase-panel.css" "$config_root/showcase-panel.css"
cp -- "$repo_root/presets/showcase/showcase-popup.css" "$config_root/showcase-popup.css"
# Local vector decorations are bundled through the CSS dependency closure
cp -- "$repo_root/presets/showcase/assets/cat-ears.svg" "$config_root/assets/cat-ears.svg"
cp -- "$repo_root/presets/showcase/assets/cat-whiskers.svg" "$config_root/assets/cat-whiskers.svg"
# Replace palette declarations once instead of emitting duplicate color definitions
awk '
  FNR == NR { if ($1 == "@define-color") palette[$2] = $0; next }
  $1 == "@define-color" && $2 in palette { print palette[$2]; next }
  { print }
' "$repo_root/presets/showcase/palette.css" \
  "$repo_root/crates/unixnotis-core/assets/base.css" > "$config_root/base.css"

# The normal exporter captures imports and script dependencies into the bundle
XDG_CONFIG_HOME="$stage" "$ctl" preset export "$output"
