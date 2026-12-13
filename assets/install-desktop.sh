#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "${script_dir}/.." && pwd)"
data_home="${XDG_DATA_HOME:-${HOME}/.local/share}"
cache_home="${XDG_CACHE_HOME:-${HOME}/.cache}"

app_dir="${data_home}/applications"
hicolor_dir="${data_home}/icons/hicolor"
icon_scalable_dir="${hicolor_dir}/scalable/apps"
icon_symbolic_dir="${hicolor_dir}/symbolic/apps"

if [[ $# -ge 1 ]]; then
  exec_path="$1"
elif command -v oncilla >/dev/null 2>&1; then
  exec_path="$(command -v oncilla)"
elif [[ -x "${repo_root}/target/release/oncilla" ]]; then
  exec_path="${repo_root}/target/release/oncilla"
elif [[ -x "${repo_root}/target/debug/oncilla" ]]; then
  exec_path="${repo_root}/target/debug/oncilla"
else
  exec_path="oncilla"
fi

mkdir -p "${app_dir}" "${icon_scalable_dir}" "${icon_symbolic_dir}"

install -m 644 "${script_dir}/oncilla.svg" "${icon_scalable_dir}/oncilla.svg"
install -m 644 "${script_dir}/oncilla-symbolic.svg" "${icon_symbolic_dir}/oncilla-symbolic.svg"

for size in 16 22 24 32 48 64 128 256 512; do
  size_dir="${hicolor_dir}/${size}x${size}/apps"
  mkdir -p "${size_dir}"
  if command -v rsvg-convert >/dev/null 2>&1; then
    rsvg-convert -w "${size}" -h "${size}" "${script_dir}/oncilla.svg" -o "${size_dir}/oncilla.png"
  elif command -v magick >/dev/null 2>&1; then
    magick -background none -density 384 "${script_dir}/oncilla.svg" -resize "${size}x${size}" "${size_dir}/oncilla.png"
  elif [[ "${size}" -eq 256 && -f "${script_dir}/oncilla.png" ]]; then
    install -m 644 "${script_dir}/oncilla.png" "${size_dir}/oncilla.png"
  fi
done

icon_path="${hicolor_dir}/256x256/apps/oncilla.png"
if [[ ! -f "${icon_path}" ]]; then
  icon_path="${icon_scalable_dir}/oncilla.svg"
fi

escape_sed() {
  local s="$1"
  s="${s//\\/\\\\}"
  s="${s//&/\\&}"
  s="${s//|/\\|}"
  printf '%s' "${s}"
}

escaped_exec="$(escape_sed "${exec_path}")"
escaped_icon="$(escape_sed "${icon_path}")"

sed \
  -e "s|^Exec=.*|Exec=${escaped_exec}|" \
  -e "s|^Icon=.*|Icon=${escaped_icon}|" \
  "${script_dir}/oncilla.desktop" > "${app_dir}/oncilla.desktop"
chmod 644 "${app_dir}/oncilla.desktop"

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "${hicolor_dir}" >/dev/null 2>&1 || true
fi

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${app_dir}" >/dev/null 2>&1 || true
fi

rm -f "${cache_home}/icon-cache.kcache"

if command -v kbuildsycoca6 >/dev/null 2>&1; then
  kbuildsycoca6 --noincremental >/dev/null 2>&1 || true
fi

if command -v dbus-send >/dev/null 2>&1; then
  dbus-send --session --type=signal /KIconLoader org.kde.KIconLoader.iconChanged int32:0 >/dev/null 2>&1 || true
fi

echo "Installed Oncilla desktop entry (${app_dir}/oncilla.desktop) with Exec=${exec_path} and Icon=${icon_path}"
echo "Installed scalable, symbolic, and PNG icons into ${hicolor_dir}"
