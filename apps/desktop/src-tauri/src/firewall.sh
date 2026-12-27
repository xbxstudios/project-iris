# Lets phones on private networks and Tailscale reach the app. Runs as root through pkexec, see linux.rs.
# $1 is the app's name, $2 and $3 are its ports.
PATH=/usr/sbin:/usr/bin:/sbin:/bin
nets="10.0.0.0/8 172.16.0.0/12 192.168.0.0/16 100.64.0.0/10"
done=1

if command -v ufw >/dev/null && ufw status | grep -q '^Status: active'; then
  profile=/etc/ufw/applications.d/iris-phone-camera
  printf '[%s]\ntitle=%s\ndescription=Lets a phone connect to %s\nports=%s,%s/tcp\n' "$1" "$1" "$1" "$2" "$3" >"$profile" || exit 1
  for n in $nets; do ufw allow from "$n" to any app "$1" >/dev/null || { rm -f "$profile"; exit 1; }; done
  done=0
fi
if command -v firewall-cmd >/dev/null && firewall-cmd --state >/dev/null 2>&1; then
  # The app itself listens on private addresses only, so the ports are enough here.
  for p in "$2" "$3"; do
    firewall-cmd --quiet --permanent --add-port="$p/tcp" && firewall-cmd --quiet --add-port="$p/tcp" || exit 1
  done
  done=0
fi
exit $done
