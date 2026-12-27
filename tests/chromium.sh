#!/usr/bin/env bash
# Kendi eklentimizle uçtan uca: geçici ev klasörü ve geçici Chromium profili. Kullanıcının Chrome'una dokunmaz.
# Kullanım: CHROME=<Chromium ya da Chrome for Testing> tests/chromium.sh [cargo test seçenekleri]
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked
bin="$PWD/target/debug/limit-akis"
home=$(mktemp -d)
case "$(uname)" in
  Darwin) data="$home/Library/Application Support/Google/Chrome" ;;
  Linux) data="$home/.config/google-chrome" ;;
  *) data="$(cygpath -m "$home")/veri"; bin="$(cygpath -m "$bin")"; bin="${bin%.exe}.exe" ;;
esac
mkdir -p "$data" "$home/.claude"
echo '{}' > "$home/.claude/settings.json"
winhome=$home; command -v cygpath >/dev/null && winhome=$(cygpath -w "$home")
# Gerçek kurulum, yalnız geçici evde. Boş PATH: gerçek claude bulunmasın.
fake() { env -u CLAUDE_CONFIG_DIR -u LIMIT_AKIS_DIR -u XDG_CONFIG_HOME HOME="$home" USERPROFILE="$winhome" APPDATA="$winhome" "$@"; }
fake env PATH=/yok "$bin" kur
ext="$home/.limit-akis/eklenti/limit-akis-eklentisi"
command -v cygpath >/dev/null && ext=$(cygpath -w "$ext")
# exec: $! tarayıcının kendisi olsun ki sonda kapansın.
start() { exec env -u CLAUDE_CONFIG_DIR -u LIMIT_AKIS_DIR -u XDG_CONFIG_HOME HOME="$home" USERPROFILE="$winhome" APPDATA="$winhome" "$@"; }
start "$CHROME" --user-data-dir="$data" --remote-debugging-port=0 --load-extension="$ext" --no-first-run --no-default-browser-check --disable-search-engine-choice-screen --use-mock-keychain --password-store=basic ${CHROME_ARGS:-} about:blank >"$home/chrome.log" 2>&1 &
pid=$!
finish() { kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; fake env PATH=/yok "$bin" kaldir >/dev/null || true; rm -rf "$home" 2>/dev/null || true; }
trap finish EXIT
for _ in $(seq 60); do ls "$home"/.limit-akis/kopru/*.json >/dev/null 2>&1 && break; sleep 0.5; done
ls "$home"/.limit-akis/kopru/*.json >/dev/null || { echo "eklenti bağlanmadı"; tail -20 "$home/chrome.log"; exit 1; }
echo "eklenti bağlandı"
export LIMIT_AKIS_KOPRU="$winhome/.limit-akis/kopru" LIMIT_AKIS_SOCKET="$winhome/yok.sock"
since() { grep -ho '"since":[0-9]*' "$home"/.limit-akis/kopru/*.json || echo yok; }
first=$(since)
cargo test --locked "$@" -- --ignored --nocapture ${ONLY_TEST:-}
echo "bağlantı: $first → $(since) (aynıysa hiç kopmadı)"
# En sonda: eklentiyi kapatıp açar ve yeniler.
node tests/eklenti.mjs "$data" "$home/.limit-akis/kopru" "$home/.limit-akis/eklenti/limit-akis-eklentisi"
