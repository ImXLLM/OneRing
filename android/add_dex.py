#!/usr/bin/env python3
"""Append classes.dex to the APK archive at its root."""
import sys
import zipfile

apk, dex = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(apk, 'a') as z:
    z.write(dex, 'classes.dex', compress_type=zipfile.ZIP_DEFLATED)
print("classes.dex added to", apk)
