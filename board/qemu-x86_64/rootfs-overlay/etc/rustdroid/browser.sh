#!/bin/sh
# The browser is kept on the data partition with the libraries it needs. Without it there is
# nothing to do, and the launcher does not list it.
[ -x /data/browser/browser ] && exec /data/browser/browser
exec sleep 2000000000
