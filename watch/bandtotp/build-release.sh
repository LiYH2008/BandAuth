#!/bin/sh
set -eu

app_root=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
aeris_root="$app_root/vendor/aeris-ui"

case "${1:-}" in
  band10pro)
    target=xiaomi-band-10-pro-3.101.043
    suffix=10Pro
    manifest="$app_root/Canopus.band10pro.toml"
    ;;
  band11)
    target=xiaomi-band-11-4.100.179
    suffix=11
    manifest="$app_root/Canopus.band11.toml"
    ;;
  *)
    echo "Usage: $0 band10pro|band11" >&2
    exit 2
    ;;
esac

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$manifest")
package="${AERIS_PACKAGE_OUTPUT:-$app_root/dist/BandAuth-$suffix-$version.canopus}"
canopus_cli="${CANOPUS_CLI:-canopus}"
mkdir -p "$app_root/target" "$(dirname -- "$package")"
prepared=$(mktemp -d "$app_root/target/aeris-theme.XXXXXX")
staged=$(mktemp "$app_root/.Canopus.aeris-theme.XXXXXX")
candidate=$(mktemp -d "$(dirname -- "$package")/.BandAuth.XXXXXX")
trap 'rm -rf -- "$prepared" "$candidate"; rm -f -- "$staged"' EXIT

cargo run --quiet --locked --manifest-path "$aeris_root/Cargo.toml" -p aeris-theme-build -- \
  package "$target" "$app_root/aeris.config.toml" "$manifest" "$staged" "$prepared" \
  "$app_root/aeris-bitmaps.toml" "$app_root/pack-bitmaps.mjs" assets/bandtotp-mark-large.bin

# Copy non-aeris STOCK bitmap .lz4 files into the prepared output directory and
# append them to the staged manifest so canopus installs them alongside the
# aeris-{hash}.bin.lz4 resources. ensure_cached_bitmap resolves them on first use.
aeris_assets="$aeris_root/crates/aeris-ui/assets"
prepared_common="$prepared/common"
mkdir -p "$prepared_common"
for lz4 in "$aeris_assets"/*.bin.lz4; do
  base="${lz4##*/}"
  case "$base" in aeris-*) continue;; esac
  case "$base" in band11-*) [ "$suffix" = "11" ] || continue;; esac
  cp -- "$lz4" "$prepared_common/$base"
done
# Append the copied .lz4 resources to the staged manifest's [resources] files list.
# The prepared/ directory is exposed to canopus as the manifest's sibling directory.
python3 -I - "$staged" "$prepared" <<'PYEOF'
import sys, os, pathlib
staged, prepared = sys.argv[1], sys.argv[2]
common = pathlib.Path(prepared) / "common"
files = sorted(common.glob("*.bin.lz4"))
if not files:
    sys.exit(0)
staged_dir = pathlib.Path(staged).parent
rel_common = os.path.relpath(common, staged_dir)
lines = pathlib.Path(staged).read_text().splitlines(keepends=True)
# Find the closing ] of the resources.files array and insert entries before it.
# The staged TOML has one entry per line; find the last line before the ].
in_resources = False
in_files = False
insert_at = None
for i, line in enumerate(lines):
    stripped = line.strip()
    if stripped == "[resources]":
        in_resources = True
    elif stripped.startswith("[") and stripped != "[resources]":
        in_resources = False
    if in_resources and stripped.startswith("files"):
        in_files = True
    if in_files and stripped == "]":
        insert_at = i
        break
if insert_at is None:
    sys.exit(0)
additions = [f'  "{rel_common}/{f.name}",\n' for f in files]
lines[insert_at:insert_at] = additions
pathlib.Path(staged).write_text("".join(lines))
PYEOF
AERIS_PACKED_RESOURCES=1 AERIS_PACKAGED_BITMAPS=1 AERIS_COMPILED_THEME="$prepared/aeris_theme.rs" \
  "$canopus_cli" package --build --manifest "$staged" --output "$candidate/release.canopus"
"$canopus_cli" package verify "$candidate/release.canopus"
size=$(wc -c < "$candidate/release.canopus" | tr -d ' ')
if [ "$size" -gt 1000000 ]; then
  echo "Package exceeds 1,000,000-byte limit: $size" >&2
  exit 1
fi
mv -f -- "$candidate/release.canopus" "$package"
echo "Package: $package ($size bytes)"
