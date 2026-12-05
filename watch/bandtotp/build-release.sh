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
  "$app_root/aeris-bitmaps.toml" "$app_root/pack-bitmaps.mjs"

# Copy the non-aeris STOCK bitmap .lz4 files that BandAuth actually
# references at runtime (screen + aeris-ui components it uses) into the
# prepared output directory and append them to the staged manifest so
# canopus installs them alongside the aeris-{hash}.bin.lz4 resources.
# ensure_cached_bitmap resolves them on first use. The package must stay
# under 1,000,000 bytes, so this is an allowlist, not a glob.
aeris_assets="$aeris_root/crates/aeris-ui/assets"
prepared_common="$prepared/common"
mkdir -p "$prepared_common"
stock_common="timer-detail-track
timer-ring-detail-0 timer-ring-detail-1 timer-ring-detail-2 timer-ring-detail-3
timer-ring-detail-start timer-ring-detail-ends-0 timer-ring-detail-ends-1
header-background header-icon-back header-icon-x"
stock_10pro_extra="header-left header-right stop-slider-fore
round-standard-glass-neutral round-standard-glass-accent
header-button-about header-button-black header-button-primary
header-icon-add header-icon-add-orange header-icon-settings"
stock_11_extra="footer-background
round-bottom-glass-neutral round-bottom-glass-accent
band11-slide-arrow band11-slide-glass"
if [ "$suffix" = "11" ]; then
  stock_list="$stock_common $stock_11_extra"
else
  stock_list="$stock_common $stock_10pro_extra"
fi
for name in $stock_list; do
  cp -- "$aeris_assets/$name.bin.lz4" "$prepared_common/$name.bin.lz4"
done
# Append the copied .lz4 resources to the staged manifest's [resources] files list.
# toml::to_string emits the array inline or multi-line; match the files = [ ... ]
# entry under [resources] and append entries before its closing bracket.
python3 -I - "$staged" "$prepared" <<'PYEOF'
import sys, os, pathlib, re
staged, prepared = sys.argv[1], sys.argv[2]
common = pathlib.Path(prepared) / "common"
files = sorted(common.glob("*.bin.lz4"))
if not files:
    sys.exit(0)
staged_dir = pathlib.Path(staged).parent
rel_common = os.path.relpath(common, staged_dir)
text = pathlib.Path(staged).read_text()
additions = "".join(f'  "{rel_common}/{f.name}",\n' for f in files)
pattern = re.compile(r"(\[resources\][^\[]*?files\s*=\s*\[)([^\]]*)(\])", re.S)
m = pattern.search(text)
if m is None:
    sys.exit(1)
entries = m.group(2).rstrip()
if entries and not entries.endswith(","):
    entries += ","
new_body = "\n" + entries + additions.rstrip("\n") + " "
pathlib.Path(staged).write_text(text[:m.start(2)] + new_body + text[m.end(2):])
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
