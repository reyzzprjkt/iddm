#!/usr/bin/env bash
# IDDM Fase 1 emulator test: install debug x86_64 APK (same source as
# release; release APK is ARM-only so it cannot run on x86_64 emulator),
# drive the real UI via adb + uiautomator, screenshot every stage.
set -u
OUT="${OUT:-emulator-proof}"
mkdir -p "$OUT"
RES="$OUT/results.txt"
: > "$RES"
PKG="id.reyzzprjkt.iddm"
URL="https://github.com/reyzzprjkt/iddm/releases/download/v0.1.5/app-universal-release.apk"
log(){ echo "$1" | tee -a "$RES"; }
shot(){ adb exec-out screencap -p > "$OUT/$1.png" 2>/dev/null; }
dump(){ adb shell uiautomator dump /sdcard/ui.xml >/dev/null 2>&1; adb exec-out cat /sdcard/ui.xml > "$OUT/ui-$1.xml" 2>/dev/null; }
# tap first node whose text/content-desc contains $1
tap_text(){
  dump tap
  python3 - "$1" "$OUT/ui-tap.xml" <<'PY' > /tmp/tapxy
import re,sys
needle,path=sys.argv[1],sys.argv[2]
xml=open(path,encoding='utf-8',errors='ignore').read()
for m in re.finditer(r'<node[^>]*>',xml):
    n=m.group(0)
    txt=re.search(r'text="([^"]*)"',n).group(1)
    desc=re.search(r'content-desc="([^"]*)"',n).group(1)
    if needle.lower() in (txt+' '+desc).lower():
        b=re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"',n)
        if b:
            x1,y1,x2,y2=map(int,b.groups()); print((x1+x2)//2,(y1+y2)//2); break
PY
  if [ -s /tmp/tapxy ]; then read -r X Y < /tmp/tapxy; adb shell input tap "$X" "$Y"; return 0; fi
  return 1
}
# tap node whose text/content-desc EXACTLY equals $1 (avoids substring
# false hits like chip "Mengunduh" when looking for submit "Unduh Sekarang")
tap_exact(){
  dump tap
  python3 - "$1" "$OUT/ui-tap.xml" <<'PY' > /tmp/tapxy
import re,sys
needle,path=sys.argv[1].strip().lower(),sys.argv[2]
xml=open(path,encoding='utf-8',errors='ignore').read()
for m in re.finditer(r'<node[^>]*>',xml):
    n=m.group(0)
    txt=re.search(r'text="([^"]*)"',n).group(1).strip().lower()
    desc=re.search(r'content-desc="([^"]*)"',n).group(1).strip().lower()
    if needle in (txt,desc):
        b=re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"',n)
        if b:
            x1,y1,x2,y2=map(int,b.groups()); print((x1+x2)//2,(y1+y2)//2); break
PY
  if [ -s /tmp/tapxy ]; then read -r X Y < /tmp/tapxy; adb shell input tap "$X" "$Y"; return 0; fi
  return 1
}
has_text(){ dump chk; grep -qi "$1" "$OUT/ui-chk.xml"; }
# tap at fraction of screen size (WebView accessibility does not expose
# some button texts, so coordinate fallback measured from screenshots)
tap_frac(){
  SIZE="$(adb shell wm size | grep -o '[0-9]*x[0-9]*' | tail -n1)"
  W="${SIZE%x*}"; H="${SIZE#*x}"
  X="$(awk -v w="$W" -v f="$1" 'BEGIN{printf "%d", w*f}')"
  Y="$(awk -v h="$H" -v f="$2" 'BEGIN{printf "%d", h*f}')"
  log "tap koordinat relatif $1,$2 -> $X,$Y (layar ${W}x${H})"
  adb shell input tap "$X" "$Y"
}
# count nodes whose text exactly equals $1 (chip filter "Selesai" alone = 1;
# a finished card adds a second exact "Selesai" status node)
count_exact(){ dump chk; python3 - "$1" "$OUT/ui-chk.xml" <<'PY'
import re,sys
needle,path=sys.argv[1].strip().lower(),sys.argv[2]
xml=open(path,encoding='utf-8',errors='ignore').read()
print(sum(1 for m in re.finditer(r'<node[^>]*>',xml)
          if re.search(r'text="([^"]*)"',m.group(0)).group(1).strip().lower()==needle))
PY
}

APK="$(find src-tauri/gen/android/app/build/outputs/apk -name '*.apk' | head -n1)"
log "APK tes: $APK"
if adb install -r "$APK" > "$OUT/install.log" 2>&1; then log "install: BISA"; else log "install: GAGAL"; cat "$OUT/install.log"; exit 1; fi
# Launcher proof: blue variant-C icon. Fresh installs are not on the
# home screen, so open the app drawer (swipe up) and screenshot there;
# IDDM sorts near the top alphabetically, second swipe as backup.
adb shell input keyevent HOME; sleep 2; shot 00-launcher
SIZE="$(adb shell wm size | grep -o '[0-9]*x[0-9]*' | tail -n1)"; W="${SIZE%x*}"; H="${SIZE#*x}"
adb shell input swipe $((W/2)) $((H*85/100)) $((W/2)) $((H*35/100)) 300; sleep 2; shot 00b-drawer
if ! has_text "IDDM"; then
  adb shell input swipe $((W/2)) $((H*85/100)) $((W/2)) $((H*35/100)) 300; sleep 2; shot 00c-drawer2
fi
has_text "IDDM" && log "ikon launcher: IDDM ketemu di app drawer (cek screenshot 00b/00c biru varian C)" || log "ikon launcher: IDDM tidak terdeteksi teks di drawer (cek screenshot 00b/00c)"
adb shell cmd package resolve-activity --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER "$PKG" > "$OUT/launcher.txt" 2>&1 || true
adb shell dumpsys package "$PKG" > "$OUT/package.txt" 2>&1 || true
log "ikon launcher: screenshot 00-launcher (cek biru varian C)"
adb shell pm grant "$PKG" android.permission.POST_NOTIFICATIONS 2>/dev/null || true
adb shell pm grant "$PKG" android.permission.WRITE_EXTERNAL_STORAGE 2>/dev/null || true
adb shell pm grant "$PKG" android.permission.READ_EXTERNAL_STORAGE 2>/dev/null || true

adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
sleep 8; shot 01-buka; dump 01
if adb shell pidof "$PKG" >/dev/null; then log "buka aplikasi: BISA (proses hidup)"; else log "buka aplikasi: GAGAL/crash"; adb logcat -d > "$OUT/logcat.txt"; exit 1; fi
has_text "IDDM" && log "UI tampil (teks IDDM): BISA" || log "UI tampil: TIDAK TERDETEKSI di accessibility tree (cek screenshot)"

# Clipboard: set via appops/cmd if available, then refocus app
adb shell cmd clipboard set -t text/plain "$URL" >/dev/null 2>&1 || log "clipboard set via adb: tidak didukung emulator ini"
adb shell input keyevent HOME; sleep 1
adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1; sleep 4
shot 02-clipboard
has_text "Tautan terdeteksi" && log "clipboard watch: BISA" || log "clipboard watch: TIDAK MUNCUL (mungkin adb tidak bisa set clipboard / izin)"

# Add download via FAB (content-desc "Tambah URL")
if tap_text "Tambah URL"; then log "tombol tambah: ketemu"; else log "tombol tambah: TIDAK ketemu via accessibility, tap koordinat FAB"; adb shell wm size; adb shell input tap 990 2100; fi
sleep 2; shot 03-dialog
tap_text "https://" || true
sleep 1
adb shell input text "$(echo "$URL" | sed 's/ /%s/g')"
sleep 1; shot 04-url-terisi
# Close keyboard first: BACK while IME is up only hides the keyboard,
# it does not dismiss the dialog. Then exact-tap the real submit button
# "Unduh Sekarang" (src/i18n.ts startBtn) — substring tap hit chip
# "Mengunduh" last run and the download never started.
adb shell input keyevent BACK; sleep 1
if ! tap_exact "Unduh Sekarang"; then
  # button may be below the fold: swipe dialog content up, retry
  adb shell input swipe 540 1800 540 900 300; sleep 1; shot 04b-dialog-scroll
  if ! tap_exact "Unduh Sekarang"; then
    # Run2 proof: dialog fully visible in 04b but WebView accessibility
    # does not expose the button text. Coordinate fallback, center of
    # "Unduh Sekarang" measured from run2 04b (1080x2400): x=0.699, y=0.744.
    log "tombol submit: tap_exact gagal, fallback koordinat"
    tap_frac 0.699 0.744; sleep 2; shot 04c-setelah-tap-submit
  fi
fi
sleep 5; shot 05-download-jalan; dump 05
has_text "app-universal-release.apk" && log "download muncul di daftar: BISA" || log "download di daftar: TIDAK TERDETEKSI (cek screenshot)"

# Pause then resume if buttons exist (content-desc Jeda/Lanjutkan)
if tap_text "Jeda"; then sleep 3; shot 06-pause; log "pause: tombol ketemu+ditekan"
  if tap_text "Lanjutkan"; then sleep 3; log "resume: tombol ketemu+ditekan"; else log "resume: tombol TIDAK ketemu"; fi
else log "pause/resume: tombol TIDAK ketemu (mungkin download keburu selesai)"; fi

# Wait for completion: file in category folder (apk -> Programs)
DONE=""
for i in $(seq 1 30); do
  if adb shell "ls /sdcard/Download/IDDM/Programs/ 2>/dev/null" | grep -q "app-universal-release.apk"; then DONE=1; break; fi
  sleep 5
done
shot 07-selesai; dump 07
adb shell "find /sdcard/Download/IDDM -type f 2>/dev/null" > "$OUT/files.txt" || true
if [ -n "$DONE" ]; then log "download selesai + folder kategori Programs: BISA"; else log "download selesai/folder: TIDAK TERBUKTI (lihat files.txt)"; fi
adb shell "ls -l /sdcard/Download/IDDM/Programs/ 2>/dev/null" >> "$OUT/files.txt" || true
# Not bare has_text "Selesai": the filter chip alone false-positived last
# run. Require the filename in UI AND a second exact "Selesai" node
# (chip + finished-card status), file-in-folder above is primary proof.
if has_text "app-universal-release.apk" && [ "$(count_exact "Selesai")" -ge 2 ]; then log "status Selesai di UI (nama file + status kartu): BISA"; else log "status Selesai di UI: TIDAK TERBUKTI (nama file/status kartu tidak lengkap)"; fi

# Notifications
adb shell dumpsys notification --noredact > "$OUT/notifications.txt" 2>/dev/null || true
grep -q "$PKG" "$OUT/notifications.txt" && log "notifikasi: ADA dari IDDM" || log "notifikasi: tidak ketemu di dumpsys"

# Persistence: force-stop, relaunch, history still there
adb shell am force-stop "$PKG"; sleep 2
adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1; sleep 6
shot 08-riwayat; dump 08
has_text "app-universal-release.apk" && log "riwayat persisten setelah tutup-buka: BISA" || log "riwayat persisten: TIDAK TERDETEKSI (cek screenshot)"
adb logcat -d > "$OUT/logcat.txt" 2>/dev/null || true
log "SELESAI"
cat "$RES"
