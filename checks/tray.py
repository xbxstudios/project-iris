# Stands in for a desktop's tray in tray.mjs. Reads one order per line and answers with one line of JSON:
# "labels" lists the menu, "click" is a left click, "menu <label>" chooses an entry. Needs python3-gi.
import json, sys
from gi.repository import Gio, GLib

NAME, PATH = "org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher"
XML = f"""<node><interface name="{NAME}">
<method name="RegisterStatusNotifierItem"><arg type="s" direction="in"/></method>
<method name="RegisterStatusNotifierHost"><arg type="s" direction="in"/></method>
<property name="IsStatusNotifierHostRegistered" type="b" access="read"/>
<property name="RegisteredStatusNotifierItems" type="as" access="read"/>
<property name="ProtocolVersion" type="i" access="read"/>
</interface></node>"""
bus, item = Gio.bus_get_sync(Gio.BusType.SESSION), None


def called(_c, sender, _p, _i, method, args, answer):
    global item
    if method == "RegisterStatusNotifierItem":
        what = args.unpack()[0]
        item = (sender, what) if what.startswith("/") else (what, "/StatusNotifierItem")
    answer.return_value(None)


def asked(_c, _s, _p, _i, prop):
    return {
        "IsStatusNotifierHostRegistered": GLib.Variant("b", True),
        "RegisteredStatusNotifierItems": GLib.Variant("as", [item[0] + item[1]] if item else []),
        "ProtocolVersion": GLib.Variant("i", 0),
    }[prop]


def call(path, interface, method, args):
    return bus.call_sync(item[0], path, interface, method, args, None, Gio.DBusCallFlags.NONE, 3000).unpack()


def menu():
    props = "org.freedesktop.DBus.Properties"
    path = call(item[1], props, "Get", GLib.Variant("(ss)", ("org.kde.StatusNotifierItem", "Menu")))[0]
    _, (_, _, entries) = call(path, "com.canonical.dbusmenu", "GetLayout", GLib.Variant("(iias)", (0, -1, [])))
    return path, {p.get("label", "-"): i for i, p, _ in entries}


def order(_source, _why):
    line = sys.stdin.readline().strip()
    if not line:
        loop.quit()
        return False
    try:
        if not item:
            out = None
        elif line == "click":
            out = call(item[1], "org.kde.StatusNotifierItem", "Activate", GLib.Variant("(ii)", (0, 0)))
        elif line == "labels":
            out = list(menu()[1])
        else:
            path, entries = menu()
            event = (entries[line.removeprefix("menu ")], "clicked", GLib.Variant("s", ""), 0)
            out = call(path, "com.canonical.dbusmenu", "Event", GLib.Variant("(isvu)", event))
    except Exception as e:
        out = {"error": str(e)}
    print(json.dumps(out), flush=True)
    return True


bus.register_object(PATH, Gio.DBusNodeInfo.new_for_xml(XML).interfaces[0], called, asked, None)
Gio.bus_own_name_on_connection(bus, NAME, Gio.BusNameOwnerFlags.NONE, None, None)
GLib.io_add_watch(sys.stdin, GLib.IO_IN | GLib.IO_HUP, order)
loop = GLib.MainLoop()
loop.run()
