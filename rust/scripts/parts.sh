#!/usr/bin/env bash
# Collects GTK, libadwaita and what they need from this computer, for systems that don't have them. The oldest Linux that
# OddSnap runs on has to be the one that does this. All of it may be passed on: LGPL, or freer.
#
#   rust/scripts/parts.sh <program> <folder for the result>
set -euo pipefail
program=$1 parts=$2
mkdir -p "$parts/share/glib-2.0/schemas" "$parts/share/icons/Adwaita"
libraries=$(dirname "$(ldconfig -p | sed -n 's/.*libgtk-4\.so\.1 .*=> //p' | head -1)")
loaders=$(ls -d "$libraries"/gdk-pixbuf-2.0/2.10.0)

# Every system with windows has these, and they belong to its kernel, its graphics card and its C library. Not every one
# has the parts of Wayland that only GTK uses.
system='^(ld-linux.*|lib(c|m|dl|rt|pthread|resolv|util|nsl|anl|stdc\+\+|gcc_s|GL|EGL|GLX|GLdispatch|OpenGL|GLESv.*|drm.*|gbm|vulkan|X11|X11-xcb|xcb.*|wayland-(client|server)|fontconfig|freetype|expat|z|com_err|asound|udev|systemd|selinux))\.so'
add() {
    ldd "$1" | sed -n 's/.*=> \(\/[^ ]*\) .*/\1/p' | while read -r library; do
        name=$(basename "$library")
        [[ $name =~ $system ]] || [ -e "$parts/$name" ] || cp -L "$library" "$parts/$name"
    done
}
add "$program"
# Its icons are SVG pictures.
cp "$loaders/loaders/libpixbufloader-svg.so" "$parts/"
add "$loaders/loaders/libpixbufloader-svg.so"
"$libraries/gdk-pixbuf-2.0/gdk-pixbuf-query-loaders" "$loaders/loaders/libpixbufloader-svg.so" | sed "s:\"$loaders/loaders/:\":" > "$parts/loaders.cache"

cp /usr/share/glib-2.0/schemas/org.gtk.gtk4.*.xml "$parts/share/glib-2.0/schemas/"
cp /usr/share/glib-2.0/schemas/org.gnome.desktop.{interface,enums,a11y,sound,wm.preferences,privacy}*.xml "$parts/share/glib-2.0/schemas/" 2>/dev/null || true
glib-compile-schemas "$parts/share/glib-2.0/schemas"
rm "$parts"/share/glib-2.0/schemas/*.xml
cp /usr/share/icons/Adwaita/index.theme "$parts/share/icons/Adwaita/"
for kind in symbolic scalable; do
    [ ! -d /usr/share/icons/Adwaita/$kind ] || cp -rL /usr/share/icons/Adwaita/$kind "$parts/share/icons/Adwaita/"
done
mkdir -p "$parts/licenses"
for file in "$parts"/*.so*; do
    package=$(dpkg-query -S "$(basename "$file")" 2>/dev/null | head -1 | cut -d: -f1)
    [ -z "$package" ] || [ -e "$parts/licenses/$package" ] || cp -L "/usr/share/doc/$package/copyright" "$parts/licenses/$package" 2>/dev/null || true
done
du -sh "$parts"
