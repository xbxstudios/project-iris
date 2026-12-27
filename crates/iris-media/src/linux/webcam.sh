# Sets up or removes the virtual webcam. Runs as root through pkexec, see webcam.rs for the exit codes.
options=/etc/modprobe.d/iris-webcam.conf
load=/etc/modules-load.d/iris-webcam.conf
module=/sys/module/v4l2loopback
PATH=/usr/sbin:/usr/bin:/sbin:/bin

unload() { [ ! -d "$module" ] || modprobe -r v4l2loopback; }

case "$1" in
install)
  modinfo v4l2loopback >/dev/null 2>&1 || exit 10
  # Somebody else's settings would be mixed with ours, and their camera would lose its name.
  for f in /etc/modprobe.d/*.conf; do
    [ "$f" = "$options" ] || ! grep -qs '^[[:space:]]*options[[:space:]]\{1,\}v4l2loopback' "$f" || exit 12
  done
  unload || exit 11
  mkdir -p /etc/modprobe.d /etc/modules-load.d
  # Chrome and others only accept a camera that offers nothing but pictures, hence exclusive_caps.
  printf 'options v4l2loopback exclusive_caps=1 card_label="%s"\n' "$2" >"$options" || exit 1
  # Loads it whenever Linux starts.
  echo v4l2loopback >"$load" || exit 1
  modprobe v4l2loopback || { rm -f "$options" "$load"; exit 13; }
  udevadm settle -t 5 2>/dev/null
  exit 0
  ;;
remove)
  unload || exit 11
  rm -f "$options" "$load"
  ;;
*) exit 2 ;;
esac
