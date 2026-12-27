#!/bin/sh
# Removes what Iris set up with admin rights: the webcam and the firewall rule. An update keeps both.
case "$1" in remove | purge) ;; *) exit 0 ;; esac

options=/etc/modprobe.d/iris-webcam.conf
if [ -f "$options" ]; then
  # A camera in use stays until the next restart.
  modprobe -r v4l2loopback 2>/dev/null
  rm -f "$options" /etc/modules-load.d/iris-webcam.conf
fi

profile=/etc/ufw/applications.d/iris-phone-camera
if [ -f "$profile" ]; then
  name=$(sed -n '1s/^\[\(.*\)\]$/\1/p' "$profile")
  for n in 10.0.0.0/8 172.16.0.0/12 192.168.0.0/16 100.64.0.0/10; do ufw delete allow from "$n" to any app "$name" >/dev/null 2>&1; done
  rm -f "$profile"
fi
exit 0
