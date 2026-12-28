#!/usr/bin/env bash
# Builds the web browser and puts it, with the libraries it needs and its pages, on a disk of its
# own, dist/rustdroid-browser.img, which the system mounts read only. It cannot be part of the
# initramfs: it is some 340 MB, and needs glibc where the rest of the system is static.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../crates/rd-browser"
OUT=$(realpath -m ../../dist/rustdroid-browser.img)
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:?}/browser"
cargo build --release --locked -j "${JOBS:-8}"

ROOT=$(mktemp -d)
B=$ROOT
mkdir -p "$B/lib" "$B/pages" "$B/fonts" "$B/egl"
cp "$CARGO_TARGET_DIR/release/rd-browser" "$B/program"
cp pages/*.html "$B/pages/"
cp /usr/share/fonts/truetype/dejavu/*.ttf /usr/share/fonts/opentype/inter/Inter-{Regular,SemiBold}.otf "$B/fonts/"

# Servo will not start without the certificates it checks sites against.
cp /etc/ssl/certs/ca-certificates.crt "$B/"

# What is loaded only as it runs: the software OpenGL.
LIBS=/usr/lib/x86_64-linux-gnu
loaded=("$LIBS"/libEGL.so.1 "$LIBS"/libEGL_mesa.so.0 "$LIBS"/libGLESv2.so.2 "$LIBS"/libGL.so.1 "$LIBS"/libgbm.so.1)
for driver in "$LIBS"/dri/swrast_dri.so "$LIBS"/dri/kms_swrast_dri.so; do [[ -e $driver ]] && loaded+=("$driver"); done
# Each of those, and everything they and the program are linked with.
{ printf '%s\n' "${loaded[@]}"; ldd "$B/program" "${loaded[@]}" | grep -o '/[^ :]*\.so[^ :]*'; } | sort -u |
    while read -r lib; do [[ -e $lib ]] && cp -L --update=none "$lib" "$B/lib/$(basename "$lib")"; done
cp -L /lib64/ld-linux-x86-64.so.2 "$B/lib/"
sed 's|"library_path" *: *"[^"]*"|"library_path": "/opt/browser/lib/libEGL_mesa.so.0"|' \
    /usr/share/glvnd/egl_vendor.d/50_mesa.json >"$B/egl/50_mesa.json"
cat >"$B/fonts.conf" <<'CONF'
<?xml version="1.0"?>
<fontconfig>
  <dir>/opt/browser/fonts</dir>
  <cachedir>/tmp/fontconfig</cachedir>
  <alias><family>sans-serif</family><prefer><family>Inter</family><family>DejaVu Sans</family></prefer></alias>
  <alias><family>serif</family><prefer><family>DejaVu Serif</family></prefer></alias>
  <alias><family>monospace</family><prefer><family>DejaVu Sans Mono</family></prefer></alias>
</fontconfig>
CONF
cat >"$B/browser" <<'RUN'
#!/bin/sh
B=/opt/browser
export HOME=/tmp XDG_RUNTIME_DIR=/tmp
export FONTCONFIG_FILE=$B/fonts.conf SSL_CERT_FILE=$B/ca-certificates.crt
export __EGL_VENDOR_LIBRARY_DIRS=$B/egl LIBGL_DRIVERS_PATH=$B/lib GBM_BACKENDS_PATH=$B/lib
export EGL_PLATFORM=surfaceless LIBGL_ALWAYS_SOFTWARE=1
exec $B/lib/ld-linux-x86-64.so.2 --library-path $B/lib $B/program
RUN
chmod -R a+rX "$ROOT"
chmod a+x "$B/browser" "$B/program" "$B/lib/ld-linux-x86-64.so.2"
rm -f "$OUT"
# Its size and a fifth again, for what the file system itself takes.
truncate -s $(($(du -sk "$ROOT" | cut -f1) * 12 / 10))K "$OUT"
mkfs.ext4 -q -F -m 0 -d "$ROOT" "$OUT"
rm -rf "$ROOT"
echo "Built dist/rustdroid-browser.img"
