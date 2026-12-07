#!/bin/sh
# Hands the app's requests to nasdepot, which answers signed-in DSM administrators.
pkg=${SCRIPT_NAME#*/3rdparty/}
pkg=${pkg%%/*}
case "$pkg" in '' | *[!A-Za-z0-9_-]*) pkg=SmartNASDepot ;; esac
exec "/var/packages/$pkg/target/bin/nasdepot" dsm-api "/var/packages/$pkg/var"
