#!/usr/bin/env bash
# Dentro il contenitore: compila la libreria e crea l'apk.   compila.sh profilo abi(aarch64|x86_64) uscita.apk versione
set -euo pipefail
profilo=$1 abi=$2 uscita=$3 v=$4
IFS=. read -r a b c <<< "$v"; codice=$((a * 10000 + b * 100 + c))
t=$abi-linux-android; T=${t//-/_}; ndk=$ANDROID_NDK_ROOT/toolchains/llvm/prebuilt/linux-x86_64/bin; st=$ANDROID_HOME/build-tools/35.0.0; jar=$ANDROID_HOME/platforms/android-35/android.jar
export "CC_$T=$ndk/${t}26-clang" "CXX_$T=$ndk/${t}26-clang++" "AR_$T=$ndk/llvm-ar" "CARGO_TARGET_${T^^}_LINKER=$ndk/${t}26-clang"
export RUSTFLAGS="--remap-path-prefix=/cargo=/cargo -C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-Wl,-z,defs"
cargo rustc --locked --lib --crate-type cdylib --profile "$profilo" --target "$t"
d=$(mktemp -d); cd "$d"; m=/app/pacchetti/android
case $abi in aarch64) cartella=arm64-v8a ;; *) cartella=$abi ;; esac
mkdir -p lib/$cartella classi gen
cp "$CARGO_TARGET_DIR/$t/$profilo/libpallauncher.so" lib/$cartella/
cp $m/AndroidManifest.xml .
# solo per le prove con un finto GitHub sul PC
[ -z "${PALLAUNCHER_FINTO:-}" ] || sed -i 's/<application /<application android:usesCleartextTraffic="true" /' AndroidManifest.xml
$st/aapt2 compile --dir $m/res -o res.zip
$st/aapt2 link -o app.apk -I $jar --manifest AndroidManifest.xml --java gen --min-sdk-version 26 --target-sdk-version 35 --version-code $codice --version-name "$v" res.zip
javac -nowarn -encoding UTF-8 --release 8 -cp $jar -d classi $(find $m/java gen -name '*.java') 2>&1 | grep -v "warning\|^Note" || true
$st/d8 --release --min-api 26 --lib $jar --output . $(find classi -name '*.class')
if [ -d /licenze ]; then mkdir assets; cp /licenze/*.txt assets/; fi
python3 - lib/$cartella/libpallauncher.so classes.dex assets/*.txt <<'P'
import os, sys, zipfile
with zipfile.ZipFile("app.apk", "a", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for f in sys.argv[1:]:
        if os.path.exists(f): z.write(f)
P
$st/zipalign -f 4 app.apk allineato.apk
$st/apksigner sign --ks /firma/chiave.p12 --ks-pass file:/firma/password --out "$uscita" allineato.apk
rm -f "$uscita.idsig"
$st/apksigner verify --print-certs "$uscita" | head -1
