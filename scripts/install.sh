#!/bin/sh
# Offline Unix installer. Run with Lathe closed, from extracted runner artifact.
set -eu
src=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd -P)
case $(uname -s) in
  Linux) os=linux; default_root=${XDG_DATA_HOME:-"$HOME/.local/share"}/lathe-data/extensions ;;
  Darwin) os=macos; default_root="$HOME/Library/Application Support/Lathe/extensions" ;;
  *) echo 'Unsupported client OS' >&2; exit 1 ;;
esac
root=${1:-$default_root}
mkdir -p "$root/installed"
root=$(CDPATH= cd -- "$root" && pwd -P)
dest=$root/installed/lathe-run-configurations
[ "$src" != "$dest" ] || { echo 'Run from the extracted artifact' >&2; exit 1; }
grep -q 'version = "0.6.0"' "$src/extension.toml"
if grep -q '^\[\[capabilities\]\]' "$src/extension.toml"; then echo 'Expected original manifest' >&2; exit 1; fi
# Refuse control characters in paths (TOML/JSON generation below).
if printf '%s' "$dest" | LC_ALL=C grep -q '[[:cntrl:]]'; then echo 'Control character in install path' >&2; exit 1; fi
stage=$(mktemp -d "$root/host-bridge-stage.XXXXXX")
trap 'rm -rf "$stage"' EXIT HUP INT TERM
cp -R "$src/." "$stage/"
# Install exact grants for all fixed operations.
printf '[\n' > "$stage/host-bridge-grants.json"
first=1
for arch in x86_64 aarch64; do
  rel=native/$os-$arch/lathe-host-bridge
  [ -f "$stage/$rel" ]
  chmod +x "$stage/$rel"
  exe=$(printf '%s' "$dest/$rel" | sed 's/\\/\\\\/g; s/"/\\"/g')
  for op in ping capabilities guard panel debug-picker publish cleanup-list cleanup; do
    printf '\n[[capabilities]]\nkind = "process:exec"\ncommand = "%s"\nargs = ["%s"]\n' "$exe" "$op" >> "$stage/extension.toml"
    if [ "$first" -eq 0 ]; then printf ',\n' >> "$stage/host-bridge-grants.json"; fi
    first=0
    printf '  {"kind":"process:exec","command":"%s","args":["%s"]}' "$exe" "$op" >> "$stage/host-bridge-grants.json"
  done
done
printf '\n]\n' >> "$stage/host-bridge-grants.json"
backup=$root/host-bridge-previous.$(basename "$stage")
if [ -e "$dest" ]; then mv "$dest" "$backup"; fi
if ! mv "$stage" "$dest"; then
  if [ -e "$backup" ]; then mv "$backup" "$dest"; fi
  exit 1
fi
trap - EXIT HUP INT TERM
printf 'Installed %s\nPrevious extension, if any: %s\nWork untouched. If restricted, merge host-bridge-grants.json into granted_extension_capabilities.\n' "$dest" "$backup"
