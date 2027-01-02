# The programs of the system, for the scripts that build and check it. Sourced, not run.

# Installed in /usr/bin of the image.
SYSTEM_PROGRAMS=(
    rd-init rd-servicemanager rd-logd rd-configd rd-eventd rd-hello-service rd-storaged rd-netd rd-powerd rd-sensord rd-audiod rd-indexd rd-mediad rd-timed rd-notifyd rd-downloadd rd-debugd
    rd-packaged rd-compositor rd-appmanager rd-permissiond rd-sandbox rd-run-as
    rd-launcher rd-system-bars rd-lockscreen rd-keyboard rd-dialog rd-picker rd-settings rd-themes
    rd-probe rd-probe-app rd-health
)
# Shipped as packages, and installed at boot: program, then package name.
BUNDLED_APPS=(rd-sketch:sketch rd-info:info rd-notes:notes rd-calculator:calculator rd-clock:clock rd-files:files rd-music:music)
