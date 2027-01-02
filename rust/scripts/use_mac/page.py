"""A window behind OddSnap for `run.py`, which writes down every key and click that reaches it.

pattern: the whole screen, and every pixel says where it is, so a capture can be compared with what was there.
small:   the same in a window at 360, 240 that is 520 × 340 large, with nothing around it.
long:    rows with a color of their own, which scroll.
notes:   an empty text to paste into.
"""
import json
import sys
import time

import numpy
import objc
import Quartz
from AppKit import (NSApplication, NSBackingStoreBuffered, NSColor, NSEvent, NSFont, NSGraphicsContext, NSMakeRect, NSRectFill, NSScreen, NSTextView, NSTimer,
                    NSView, NSWindow)
from Foundation import NSData, NSObject

from base import pattern

kind, log = sys.argv[1:3]
main = NSScreen.screens()[0]
scale, height = main.backingScaleFactor(), main.frame().size.height
SMALL = (360, 240, 880, 580)
LONG = (300, 200, 800, 640)
ROW = 40


def heard(what, **more):
    with open(log, "a", encoding="utf-8") as file:
        file.write(json.dumps({"what": what, "time": time.time(), **more}) + "\n")


def points(area):
    """From pixels from the top to points from the bottom."""
    left, top, right, bottom = (value / scale for value in area)
    return NSMakeRect(left, height - bottom, right - left, bottom - top)


class Window(NSWindow):
    # One without a title gets no keys otherwise.
    def canBecomeKeyWindow(self):
        return True

    def canBecomeMainWindow(self):
        return True


class Pattern(NSView):
    def drawRect_(self, _):
        context = NSGraphicsContext.currentContext().CGContext()
        Quartz.CGContextSetInterpolationQuality(context, Quartz.kCGInterpolationNone)
        Quartz.CGContextDrawImage(context, self.bounds(), self.picture)

    def acceptsFirstResponder(self):
        return True

    def keyDown_(self, _):
        """Without this macOS makes a sound."""


class Long(NSView):
    at = 0.0

    def isFlipped(self):
        return True

    def acceptsFirstResponder(self):
        return True

    def keyDown_(self, _):
        pass

    def scrollWheel_(self, event):
        by = event.scrollingDeltaY() * (1 if event.hasPreciseScrollingDeltas() else 10)
        self.at = min(max(self.at - by, 0.0), 200.0 * ROW)
        self.setNeedsDisplay_(True)

    def drawRect_(self, _):
        NSColor.whiteColor().set()
        NSRectFill(self.bounds())
        size = self.bounds().size
        for row in range(int(self.at // ROW), int((self.at + size.height) // ROW) + 1):
            # No two rows near each other look the same.
            seed = row * 7919 % 10007
            for n in range(12):
                NSColor.colorWithDeviceRed_green_blue_alpha_((seed * (n + 3) % 11) / 10, (seed * (n + 5) % 7) / 6, (row % 16) / 15, 1).set()
                NSRectFill(NSMakeRect(n * size.width / 12, row * ROW - self.at, size.width / 12 - 6, ROW - 8))


def picture_of(area):
    left, top, right, bottom = area
    pixels = numpy.zeros((bottom - top, right - left, 4), numpy.uint8)
    pixels[..., :3] = pattern(area)
    data = pixels.tobytes()
    provider = Quartz.CGDataProviderCreateWithCFData(NSData.dataWithBytes_length_(data, len(data)))
    # In the colors of the monitor, so that macOS changes none of them.
    space = Quartz.CGDisplayCopyColorSpace(Quartz.CGMainDisplayID())
    w, h = right - left, bottom - top
    return Quartz.CGImageCreate(w, h, 8, 32, w * 4, space, Quartz.kCGImageAlphaNoneSkipLast, provider, None, False, Quartz.kCGRenderingIntentDefault)


app = NSApplication.sharedApplication()
app.setActivationPolicy_(0)
whole = (0, 0, round(main.frame().size.width * scale), round(height * scale))
area = {"pattern": whole, "small": SMALL, "long": LONG, "notes": (300, 300, 900, 640)}[kind]
# With a title only where it does not matter how the edge looks.
style = 1 | 2 if kind == "notes" else 0
window = Window.alloc().initWithContentRect_styleMask_backing_defer_(points(area), style, NSBackingStoreBuffered, False)
window.setTitle_({"pattern": "Page", "small": "Small page", "long": "Long page", "notes": "Notes"}[kind])
window.setColorSpace_(main.colorSpace())
window.setHasShadow_(False)
inside = NSMakeRect(0, 0, points(area).size.width, points(area).size.height)
if kind in ("pattern", "small"):
    view = Pattern.alloc().initWithFrame_(inside)
    view.picture = picture_of(area)
elif kind == "long":
    view = Long.alloc().initWithFrame_(inside)
else:
    view = NSTextView.alloc().initWithFrame_(inside)
    view.setFont_(NSFont.systemFontOfSize_(16))
    view.setRichText_(False)
window.setContentView_(view)
window.setFrameOrigin_(points(area).origin)
window.makeKeyAndOrderFront_(None)
window.makeFirstResponder_(view)
app.activateIgnoringOtherApps_(True)

NAMES = {53: "Escape", 36: "Return"}
DOWN, UP = {1: 1, 3: 3, 25: 2}, {2: 1, 4: 3, 26: 2}


def happened(event):
    what = event.type()
    if what == 10:
        heard("key", key=NAMES.get(event.keyCode(), event.charactersIgnoringModifiers()))
    else:
        at = NSEvent.mouseLocation()
        heard("press" if what in DOWN else "release", button=(DOWN | UP)[what], x=round(at.x * scale), y=round((height - at.y) * scale))
    return event


monitor = NSEvent.addLocalMonitorForEventsMatchingMask_handler_(sum(1 << n for n in (10, *DOWN, *UP)), happened)


class Clock(NSObject):
    @objc.python_method
    def begin(self):
        NSTimer.scheduledTimerWithTimeInterval_target_selector_userInfo_repeats_(0.1, self, "tick:", None, True)
        return self

    def tick_(self, _):
        if kind == "notes":
            with open(log + ".txt", "w", encoding="utf-8") as file:
                file.write(view.string())


clock = Clock.alloc().init().begin()
heard("ready")
app.run()
