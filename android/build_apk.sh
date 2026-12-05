#!/usr/bin/env bash
# MAIRON Code — Android APK build (no gradle: aapt2 + javac + d8 + zipalign + apksigner)
set -euo pipefail
BASE=/home/z/my-project/mairon-android
BT=$BASE/tools/bt/android-14
AJAR=$BASE/tools/plat/android-34/android.jar
PROJ=$BASE/project
OUT=$PROJ/out
KEYSTORE=$BASE/mairon-android.keystore

rm -rf "$OUT"
mkdir -p "$OUT/classes"

echo "── aapt2 compile"
"$BT/aapt2" compile --dir "$PROJ/res" -o "$OUT/res.zip"

echo "── aapt2 link"
"$BT/aapt2" link -o "$OUT/base.apk" \
  -I "$AJAR" \
  --manifest "$PROJ/AndroidManifest.xml" \
  -A "$PROJ/assets" \
  --min-sdk-version 24 \
  --target-sdk-version 34 \
  --version-code 3 \
  --version-name 0.3.0 \
  "$OUT/res.zip"

echo "── javac"
if [ -x "$BASE/dl/jdk/usr/lib/jvm/java-21-openjdk-amd64/bin/javac" ]; then
  export JAVA_HOME=$BASE/dl/jdk/usr/lib/jvm/java-21-openjdk-amd64
else
  export JAVA_HOME=$(dirname $(dirname $(readlink -f $(command -v javac))))
fi
export PATH=$JAVA_HOME/bin:$PATH
export LD_LIBRARY_PATH=$JAVA_HOME/lib:/usr/lib/jvm/java-21-openjdk-amd64/lib
find "$PROJ/java" -name '*.java' > "$OUT/sources.txt"
if ! javac -encoding UTF-8 -source 1.8 -target 1.8 \
  -classpath "$AJAR" \
  -d "$OUT/classes" @"$OUT/sources.txt" > "$OUT/javac.log" 2>&1; then
  grep -v "bootstrap class path\|deprecat" "$OUT/javac.log" || true
  echo "JAVAC FAILED"; exit 1
fi
CLS_COUNT=$(find "$OUT/classes" -name '*.class' | wc -l)
echo "   compiled classes: $CLS_COUNT"
[ "$CLS_COUNT" -gt 0 ]

echo "── d8"
"$JAVA_HOME/bin/jar" cf "$OUT/classes.jar" -C "$OUT/classes" .
java -cp "$BASE/dl/r8.jar" com.android.tools.r8.D8 --release --min-api 24 \
  --lib "$AJAR" --output "$OUT" "$OUT/classes.jar" 2>&1 | grep -v warning || true
ls -la "$OUT/classes.dex"

echo "── pack classes.dex"
python3 "$BASE/add_dex.py" "$OUT/base.apk" "$OUT/classes.dex"

echo "── zipalign"
"$BT/zipalign" -f 4 "$OUT/base.apk" "$OUT/aligned.apk"

echo "── keystore"
if [ ! -f "$KEYSTORE" ]; then
  keytool -genkeypair -keystore "$KEYSTORE" -alias mairon \
    -keyalg RSA -keysize 2048 -validity 10950 \
    -storepass mairon-code-2025 -keypass mairon-code-2025 \
    -dname "CN=MAIRON Code, OU=MAIRON, O=MAIRON, C=IR"
fi

echo "── apksigner"
"$BT/apksigner" sign --ks "$KEYSTORE" --ks-pass pass:mairon-code-2025 \
  --out "$OUT/MAIRON-Android-v0.3.0.apk" "$OUT/aligned.apk"
"$BT/apksigner" verify "$OUT/MAIRON-Android-v0.3.0.apk" && echo "signature OK"

ls -la "$OUT/MAIRON-Android-v0.3.0.apk"
echo "BUILD DONE"
