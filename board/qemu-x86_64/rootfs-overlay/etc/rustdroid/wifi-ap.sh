#!/bin/sh
# Simulated Wi-Fi only (rd.wifi=1): makes a router out of the second radio and the wired port,
# in a network namespace of its own, so that the system reaches the network over the air.
# It stands for hardware outside the device, which is why it runs as root.
set -e
export PATH=/usr/sbin:/usr/bin:/sbin:/bin

phy=$(cat /sys/class/net/wlan1/phy80211/name)
ip netns add router
iw phy "$phy" set netns name router
ip link set eth0 netns router
ip -n router link add br0 type bridge
ip -n router link set eth0 master br0
ip -n router link set lo up
ip -n router link set eth0 up
ip -n router link set br0 up
ip netns exec router hostapd -B /etc/rustdroid/hostapd.conf
