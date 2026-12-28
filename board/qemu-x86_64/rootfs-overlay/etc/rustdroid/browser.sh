#!/bin/sh
# The browser is on a disk of its own with the libraries it needs. Without it there is
# nothing to do, and the launcher does not list it.
[ -x /opt/browser/browser ] && exec /opt/browser/browser
exec sleep 2000000000
