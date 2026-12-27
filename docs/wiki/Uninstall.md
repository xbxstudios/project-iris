1. Uninstall Iris in the Windows settings. If the webcam is set up, Windows asks for permission once, to remove the webcam, its task and the firewall rule.
2. Tick **Delete the application data** in the uninstaller, or delete `%LOCALAPPDATA%\dev.iris.desktop` yourself. Recordings stay.
3. If you used the home network, remove the profile on the iPhone under Settings, General, VPN & Device Management. On Android, search in the settings for **User credentials** or **User certificates** and remove it there.

**On Linux:** run `sudo apt remove iris`, which also removes the webcam and the ufw rule. Then delete `~/.local/share/dev.iris.desktop`, and `~/.config/autostart/dev.iris.desktop.desktop` if Iris started by itself. With firewalld, close the ports with `sudo firewall-cmd --permanent --remove-port=8443/tcp --remove-port=8480/tcp`.

For a build without the installer: choose **Webcam**, **Remove webcam**, turn off **Start Iris with Windows**, remove the "Iris" entries in Windows Firewall, and delete the folder above and the program.
