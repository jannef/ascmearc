# Asks an X11 window to close as its title bar's close button does: a WM_DELETE_WINDOW message
# (ICCCM's WM_PROTOCOLS). `xdotool windowclose` destroys the window instead, and `wmctrl -c` needs
# a window manager; `cargo xtask window-smoke` runs on a bare Xvfb with none (xtask/src/window_smoke.rs).
#
# Usage: python3 -I xtask/window-close.py WINDOW_ID   (DISPLAY names the X server)
# Plain Python and libX11 through ctypes: nothing to install.

import ctypes
import sys

CLIENT_MESSAGE = 33  # X.h


class ClientMessage(ctypes.Structure):
    _fields_ = [
        ("type", ctypes.c_int),
        ("serial", ctypes.c_ulong),
        ("send_event", ctypes.c_int),
        ("display", ctypes.c_void_p),
        ("window", ctypes.c_ulong),
        ("message_type", ctypes.c_ulong),
        ("format", ctypes.c_int),
        ("data", ctypes.c_long * 5),
    ]


class XEvent(ctypes.Union):
    _fields_ = [("xclient", ClientMessage), ("pad", ctypes.c_long * 24)]


def main():
    window = int(sys.argv[1], 0)
    x11 = ctypes.CDLL("libX11.so.6")
    x11.XOpenDisplay.restype = ctypes.c_void_p
    x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
    x11.XInternAtom.restype = ctypes.c_ulong
    x11.XInternAtom.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int]
    x11.XSendEvent.argtypes = [
        ctypes.c_void_p,
        ctypes.c_ulong,
        ctypes.c_int,
        ctypes.c_long,
        ctypes.POINTER(XEvent),
    ]
    x11.XFlush.argtypes = [ctypes.c_void_p]
    x11.XCloseDisplay.argtypes = [ctypes.c_void_p]

    display = x11.XOpenDisplay(None)
    if not display:
        sys.exit("window-close: cannot open the X display (is DISPLAY set?)")
    event = XEvent()
    message = event.xclient
    message.type = CLIENT_MESSAGE
    message.window = window
    message.message_type = x11.XInternAtom(display, b"WM_PROTOCOLS", 0)
    message.format = 32
    message.data[0] = x11.XInternAtom(display, b"WM_DELETE_WINDOW", 0)
    message.data[1] = 0  # CurrentTime
    if not x11.XSendEvent(display, window, 0, 0, ctypes.byref(event)):
        sys.exit("window-close: XSendEvent failed")
    x11.XFlush(display)
    x11.XCloseDisplay(display)


main()
