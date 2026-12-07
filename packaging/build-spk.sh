#!/bin/sh
# Builds a package for Synology DSM 7 from a static binary:
#   packaging/build-spk.sh path/to/nasdepot x86_64|aarch64 [output folder] [build]
set -eu

bin=${1:?binary}
arch=${2:?architecture (x86_64 or aarch64)}
out=${3:-dist}
build=${4:-1}
case "$arch" in x86_64 | aarch64) ;; *) echo "unknown architecture: $arch" >&2; exit 2 ;; esac
case "$build" in *[!0-9]* | '') echo "the build is a number" >&2; exit 2 ;; esac
root=$(cd "$(dirname "$0")/.." && pwd)
src="$root/packaging/synology"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -n 1)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
chmod 0755 "$work"

# What lands in /var/packages/SmartNASDepot/target.
target="$work/target"
install -Dm0755 "$bin" "$target/bin/nasdepot"
cp -R "$src/ui" "$target/ui"
find "$target/ui" -type d -exec chmod 0755 {} +
find "$target/ui" -type f -exec chmod 0644 {} +
chmod 0755 "$target/ui/api.cgi"
# DSM serves the files without cache headers: new addresses after every update.
sed -i "s/\"\(app\.js\|app\.css\|theme\.js\)\"/\"\1?v=${version}-${build}\"/" "$target/ui/index.html"
# Next to INFO, DSM would ask to accept the license again on every update.
install -Dm0644 "$root/LICENSE" "$target/LICENSE"
install -Dm0644 "$root/README.md" "$target/README.md"
install -Dm0644 "$root/README.de.md" "$target/README.de.md"

spk="$work/spk"
mkdir -p "$spk"
tar --owner=0 --group=0 --numeric-owner --sort=name --mtime=@0 -C "$target" -czf "$spk/package.tgz" .
cp -R "$src/conf" "$src/scripts" "$spk/"
chmod 0755 "$spk/scripts/"*
chmod 0644 "$spk/conf/"*
install -m0644 "$src/PACKAGE_ICON.PNG" "$src/PACKAGE_ICON_256.PNG" "$spk/"

description() { tr -d '\n"' <"$src/descriptions/$1.txt"; }
cat >"$spk/INFO" <<INFO
package="SmartNASDepot"
version="${version}-${build}"
os_min_ver="7.0-40000"
displayname="Smart NAS Depot"
description="$(description enu)"
description_enu="$(description enu)"
description_ger="$(description ger)"
maintainer="SoulInfernoDE"
maintainer_url="https://github.com/SoulInfernoDE/synology-nas-depot"
support_url="https://github.com/SoulInfernoDE/synology-nas-depot/issues"
helpurl="https://github.com/SoulInfernoDE/synology-nas-depot/blob/main/docs/en/dsm.md"
arch="$arch"
thirdparty="yes"
dsmuidir="ui"
dsmappname="SYNO.SDS.NASDepot.Application"
ctl_stop="yes"
silent_upgrade="yes"
support_center="no"
checksum="$(md5sum "$spk/package.tgz" | cut -d' ' -f1)"
INFO

mkdir -p "$out"
file="$out/nasdepot_${version}_dsm7_${arch}.spk"
tar --owner=0 --group=0 --numeric-owner --sort=name --mtime=@0 -C "$spk" \
    -cf "$file" INFO package.tgz conf scripts PACKAGE_ICON.PNG PACKAGE_ICON_256.PNG
echo "$file"
