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
# Pause/resume proof via the app's own speed limit (Rizqi idea:
# "pake fitur limit speed kan bisa kalo terlalu cepet"). Run6: netinst
# 795MB finished before pause could be tapped at full speed. With a
# 512 KB/s global limit set in Pengaturan first, the same ISO takes
# ~25 min, so pause/resume is easy to catch — and the observed growth
# rate proves the limiter itself. No underscore in filename (adb input
# mangles underscores). iso -> Compressed category.
URL="https://cdimage.debian.org/debian-cd/current/amd64/iso-cd/debian-13.8.0-amd64-netinst.iso"
FILE="debian-13.8.0-amd64-netinst.iso"
FULL=794820608
LIMIT_KBS=512
DEST="/sdcard/Download/IDDM/Compressed/$FILE"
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

# Run8 failure: Enter committed the limit AND closed the keyboard, so
# the following BACK exited the app to the launcher and the download
# never started. Only press BACK when the IME is actually shown.
hide_keyboard(){
  if adb shell dumpsys input_method 2>/dev/null | grep -q "mInputShown=true"; then
    adb shell input keyevent BACK; sleep 1
  else
    log "keyboard: sudah tertutup, BACK dilewati (BACK bakal keluar aplikasi)"
  fi
}
# Verify IDDM is foreground; relaunch if a stray BACK/tap left the app.
ensure_foreground(){
  if adb shell dumpsys window 2>/dev/null | grep -E "mCurrentFocus|mFocusedApp" | grep -q "$PKG"; then
    log "foreground: IDDM di depan ($1)"
  else
    log "foreground: IDDM TIDAK di depan ($1) — relaunch"
    adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1; sleep 5
    shot "02d-relaunch-$1"
    if adb shell dumpsys window 2>/dev/null | grep -E "mCurrentFocus|mFocusedApp" | grep -q "$PKG"; then
      log "foreground: IDDM kembali di depan setelah relaunch ($1)"
    else
      log "foreground: IDDM TETAP tidak di depan setelah relaunch ($1, cek screenshot 02d)"
    fi
  fi
}

# Set global speed limit (KB/s) via Pengaturan -> "Batas kecepatan
# global (KB/s)" number input (src/App.tsx SettingsPage, commits on
# blur/Enter, 0 = no limit). Label may be below the fold: swipe+retry.
# Input sits right of the label; tap there by label Y from a11y dump.
set_speed_limit(){
  VAL="$1"
  tap_exact "Pengaturan" || tap_frac 0.875 0.930
  sleep 2; shot "02b-pengaturan-$VAL"
  for try in 1 2 3; do
    dump set
    Y="$(python3 - "$OUT/ui-set.xml" <<'PYEOF'
import re,sys
xml=open(sys.argv[1],encoding='utf-8',errors='ignore').read()
for m in re.finditer(r'<node[^>]*>',xml):
    n=m.group(0)
    txt=re.search(r'text="([^"]*)"',n).group(1)
    if 'Batas kecepatan global' in txt:
        b=re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"',n)
        if b: print((int(b.group(2))+int(b.group(4)))//2); break
PYEOF
)"
    [ -n "$Y" ] && break
    adb shell input swipe 540 1700 540 800 300; sleep 1
  done
  if [ -z "$Y" ]; then log "limit speed: label Pengaturan TIDAK ketemu, limit tidak terpasang"; return 1; fi
  SIZE="$(adb shell wm size | grep -o '[0-9]*x[0-9]*' | tail -n1)"; W="${SIZE%x*}"
  adb shell input tap $((W*86/100)) "$Y"; sleep 1
  adb shell input keycombination 113 29; sleep 1
  adb shell input text "$VAL"; sleep 1
  adb shell input keyevent 66; sleep 1
  hide_keyboard
  shot "02c-limit-$VAL"
  log "limit speed: dipasang $VAL KB/s via Pengaturan (cek screenshot 02c-limit-$VAL)"
  ensure_foreground "limit-$VAL"
  tap_exact "Unduhan" || tap_frac 0.125 0.930
  sleep 2
  ensure_foreground "unduhan-$VAL"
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

# Storage check first (Rizqi: "cek penyimpanannya dulu/limitnya").
# ISO 795MB + engine preallocates full file -> need >=1,2GB free /sdcard
# (run6 measured 5.680.209.920 byte free, plenty).
adb shell df -h /data /sdcard > "$OUT/storage.txt" 2>&1 || true
FREE_KB="$(adb shell df -k /sdcard 2>/dev/null | awk 'NR==2{print $4}' | tr -d '\r')"
FREE_B=$(( ${FREE_KB:-0} * 1024 ))
log "penyimpanan emulator: $FREE_B byte bebas di /sdcard (df -h di storage.txt)"
STORAGE_OK=""
if [ "$FREE_B" -ge 1288490188 ]; then
  STORAGE_OK=1; log "penyimpanan: CUKUP untuk ISO 795MB (bebas $FREE_B byte >= 1,2GB)"
else
  log "penyimpanan: TIDAK cukup untuk ISO 795MB (bebas $FREE_B byte < 1,2GB) — download ISO dilewati"
fi

if [ -n "$STORAGE_OK" ]; then
set_speed_limit "$LIMIT_KBS"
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
hide_keyboard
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
# Run9 proof: limit speed WORKS (05 screenshot: 514 KB/s, ETA 24m).
# What failed was this script: du on /sdcard FUSE reports 0 allocated
# for the sparse preallocated file, stat size is always FULL, and the
# old pause tap (y=0.475) missed the button (card action row is at
# y=0.552 in run9 05). Measure real downloaded bytes from the app's
# own state.json via run-as (debug APK is debuggable).
STATE_PATH=""
dl_bytes(){
  if [ -z "$STATE_PATH" ]; then
    STATE_PATH="$(adb shell run-as "$PKG" find . -name state.json 2>/dev/null | tr -d '\r' | head -n1)"
  fi
  [ -n "$STATE_PATH" ] || { echo 0; return; }
  adb exec-out run-as "$PKG" cat "$STATE_PATH" 2>/dev/null | python3 -c "
import json,sys
try:
    st=json.load(sys.stdin)
    print(max([d.get('downloaded',0) for d in st.get('downloads',[])]+[0]))
except Exception:
    print(0)"
}
T0=$(date +%s); A=0; GROWN=""
for i in $(seq 1 30); do
  A="$(dl_bytes)"; A="${A:-0}"
  if [ "$A" -gt 1048576 ]; then GROWN=1; break; fi
  sleep 1
done
log "download ISO aktif: terunduh $A byte setelah $(( $(date +%s) - T0 )) dtk polling (state.json: $STATE_PATH)"
shot 05-download-jalan; dump 05
has_text "$FILE" && log "download muncul di daftar: BISA" || log "download di daftar: TIDAK TERDETEKSI (cek screenshot)"
[ -n "$GROWN" ] && log "download ISO tumbuh: BISA (terunduh $A byte)" || log "download ISO tumbuh: TIDAK TERBUKTI (terunduh $A byte)"
shot 05b-download-tumbuh
# Limiter proof: growth over 10s roughly <= limit (2x slack), far
# below unlimited emulator speed (795MB in <60s without limit).
GA="$(dl_bytes)"; GA="${GA:-0}"; sleep 10; GB="$(dl_bytes)"; GB="${GB:-0}"
RATE=$(( (GB - GA) / 10 ))
log "limit speed teramati: tumbuh $((GB-GA)) byte/10dtk = $RATE byte/dtk (limit $LIMIT_KBS KB/s = $((LIMIT_KBS*1024)) byte/dtk)"
if [ "$RATE" -gt 0 ] && [ "$RATE" -le $((LIMIT_KBS*2048)) ]; then log "limit speed: BISA (kecepatan teramati <= 2x limit)"; else log "limit speed: TIDAK TERBUKTI (rate $RATE byte/dtk)"; fi
# Pause button: first card action, run9 05 measured x=0.773 y=0.552.
tap_exact "Jeda" || tap_frac 0.773 0.552
sleep 4; shot 06-pause
S1="$(dl_bytes)"; S1="${S1:-0}"
sleep 8
S2="$(dl_bytes)"; S2="${S2:-0}"
shot 06b-pause-diam
if [ "$S1" -gt 0 ] && [ "$S1" = "$S2" ] && [ "$S2" -lt "$FULL" ]; then log "pause: BISA (terunduh diam $S1 byte selama 8 dtk, dari total $FULL)"
else log "pause: TIDAK TERBUKTI (terunduh $S1 -> $S2 byte)"; fi
has_text "Dijeda" && log "status Dijeda di UI: BISA" || log "status Dijeda di UI: tidak terdeteksi teks"

# Resume: same button spot, aria-label "Lanjutkan" when paused.
tap_exact "Lanjutkan" || tap_frac 0.773 0.552
sleep 10; shot 06c-resume
A2="$(dl_bytes)"; A2="${A2:-0}"
if [ "$A2" -gt "$S2" ]; then log "resume: BISA (terunduh tumbuh $S2 -> $A2 byte)"; else log "resume: TIDAK TERBUKTI (terunduh $S2 -> $A2 byte)"; fi

# ISO at 512 KB/s: completion not required. Pause again so the emulator
# is not downloading during persistence check; file stays partial.
tap_exact "Jeda" || tap_frac 0.773 0.552
sleep 3; shot 07-iso-parsial; dump 07
adb shell "find /sdcard/Download/IDDM -type f 2>/dev/null" > "$OUT/files.txt" || true
adb shell "ls -l /sdcard/Download/IDDM/Compressed/ 2>/dev/null" >> "$OUT/files.txt" || true
log "folder kategori Compressed: $(grep -c "$FILE" "$OUT/files.txt") file ISO parsial tercatat"
set_speed_limit 0

else
  log "download/pause/resume/riwayat ISO: DILEWATI (penyimpanan tidak cukup)"
fi

# Notifications
adb shell dumpsys notification --noredact > "$OUT/notifications.txt" 2>/dev/null || true
grep -q "$PKG" "$OUT/notifications.txt" && log "notifikasi: ADA dari IDDM" || log "notifikasi: tidak ketemu di dumpsys"

# Persistence: force-stop, relaunch, history still there
adb shell am force-stop "$PKG"; sleep 2
adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1; sleep 6
shot 08-riwayat; dump 08
if [ -z "$STORAGE_OK" ]; then log "riwayat persisten: DILEWATI (penyimpanan tidak cukup)"; elif has_text "$FILE"; then log "riwayat persisten setelah tutup-buka: BISA"; else log "riwayat persisten: TIDAK TERDETEKSI (cek screenshot)"; fi
adb logcat -d > "$OUT/logcat.txt" 2>/dev/null || true
log "SELESAI"
cat "$RES"
