// A second display that does not exist, for the checks in devices.py. Only for GitHub's machines.
//
//   display list                             every display, one a line
//   display make <width> <height> <x> <y> [2]  makes one at this place, all in points; 2: with 2 x 2 pixels in a point
//
// The display is there until this program ends. It ends when nobody writes to it any more.
// macOS has these classes, but no header for them.
#import <Cocoa/Cocoa.h>

@interface CGVirtualDisplayMode : NSObject
- (instancetype)initWithWidth:(unsigned int)width height:(unsigned int)height refreshRate:(double)rate;
@end

@interface CGVirtualDisplaySettings : NSObject
@property(retain, nonatomic) NSArray *modes;
@property(nonatomic) unsigned int hiDPI;
@end

@interface CGVirtualDisplayDescriptor : NSObject
@property(retain, nonatomic) dispatch_queue_t queue;
@property(retain, nonatomic) NSString *name;
@property(nonatomic) unsigned int maxPixelsWide, maxPixelsHigh, vendorID, productID, serialNum;
@property(nonatomic) CGSize sizeInMillimeters;
@end

@interface CGVirtualDisplay : NSObject
@property(readonly, nonatomic) unsigned int displayID;
- (instancetype)initWithDescriptor:(CGVirtualDisplayDescriptor *)descriptor;
- (BOOL)applySettings:(CGVirtualDisplaySettings *)settings;
@end

static double scaleOf(CGDirectDisplayID display) {
    CGDisplayModeRef mode = CGDisplayCopyDisplayMode(display);
    double scale = mode ? (double)CGDisplayModeGetPixelWidth(mode) / CGDisplayModeGetWidth(mode) : 0;
    CGDisplayModeRelease(mode);
    return scale;
}

static BOOL isThere(CGDirectDisplayID wanted) {
    CGDirectDisplayID all[16];
    uint32_t count = 0;
    CGGetActiveDisplayList(16, all, &count);
    for (uint32_t n = 0; n < count; n++) {
        if (all[n] == wanted) return YES;
    }
    return NO;
}

static void list(void) {
    double height = NSScreen.screens.firstObject.frame.size.height;
    for (NSScreen *screen in NSScreen.screens) {
        CGDirectDisplayID display = [screen.deviceDescription[@"NSScreenNumber"] unsignedIntValue];
        CGRect all = CGDisplayBounds(display);
        // Without the menu bar and the Dock. AppKit counts from the bottom.
        NSRect work = screen.visibleFrame;
        printf("{\"id\": %u, \"area\": [%g, %g, %g, %g], \"work\": [%g, %g, %g, %g], \"scale\": %g, \"is_main\": %s}\n", display, all.origin.x, all.origin.y,
               CGRectGetMaxX(all), CGRectGetMaxY(all), work.origin.x, height - NSMaxY(work), NSMaxX(work), height - work.origin.y, scaleOf(display),
               display == CGMainDisplayID() ? "true" : "false");
    }
}

static void turn(double seconds) {
    CFRunLoopRunInMode(kCFRunLoopDefaultMode, seconds, false);
    [NSThread sleepForTimeInterval:0.02];
}

static BOOL makeSharp(CGDirectDisplayID display, size_t width) {
    // The sharp ones are only in the longer list.
    NSDictionary *how = @{(__bridge NSString *)kCGDisplayShowDuplicateLowResolutionModes: @YES};
    NSArray *modes = CFBridgingRelease(CGDisplayCopyAllDisplayModes(display, (__bridge CFDictionaryRef)how));
    for (id one in modes) {
        CGDisplayModeRef mode = (__bridge CGDisplayModeRef)one;
        if (CGDisplayModeGetWidth(mode) != width || CGDisplayModeGetPixelWidth(mode) != 2 * width) continue;
        CGDisplayConfigRef change;
        if (CGBeginDisplayConfiguration(&change)) return NO;
        CGConfigureDisplayWithDisplayMode(change, display, mode, NULL);
        return CGCompleteDisplayConfiguration(change, kCGConfigureForSession) == kCGErrorSuccess;
    }
    return NO;
}

static int make(unsigned width, unsigned height, int x, int y, unsigned scale) {
    // With another display macOS can give the main one another size.
    CGDirectDisplayID first = CGMainDisplayID();
    CGDisplayModeRef usual = CGDisplayCopyDisplayMode(first);
    CGVirtualDisplayDescriptor *about = [[NSClassFromString(@"CGVirtualDisplayDescriptor") alloc] init];
    if (!about) {
        fprintf(stderr, "this macOS has no CGVirtualDisplay\n");
        return 2;
    }
    about.queue = dispatch_get_main_queue();
    about.name = @"Made up";
    about.maxPixelsWide = width * scale;
    about.maxPixelsHigh = height * scale;
    about.sizeInMillimeters = CGSizeMake(width * 0.25, height * 0.25);
    // 0 is refused since macOS 14.
    about.vendorID = 0x1234;
    about.productID = 0x5678 + scale;
    about.serialNum = 1;
    CGVirtualDisplay *display = [[NSClassFromString(@"CGVirtualDisplay") alloc] initWithDescriptor:about];
    CGVirtualDisplaySettings *settings = [[NSClassFromString(@"CGVirtualDisplaySettings") alloc] init];
    settings.hiDPI = scale > 1;
    settings.modes = @[[[NSClassFromString(@"CGVirtualDisplayMode") alloc] initWithWidth:width height:height refreshRate:60]];
    if (!display || ![display applySettings:settings]) {
        fprintf(stderr, "macOS does not make the display\n");
        return 3;
    }
    CGDirectDisplayID number = display.displayID;
    for (int n = 0; n < 100 && !isThere(number); n++) turn(0.1);
    if (!isThere(number)) {
        fprintf(stderr, "macOS made display %u, but does not use it\n", number);
        return 4;
    }
    turn(0.5);
    if (scale > 1 && scaleOf(number) != scale && !makeSharp(number, width)) {
        fprintf(stderr, "macOS has no mode with %u x %u pixels in a point for it\n", scale, scale);
        return 5;
    }
    turn(0.5);
    // macOS may put it at the left, or make it the main one.
    CGDisplayConfigRef change;
    CGError failed = CGBeginDisplayConfiguration(&change);
    if (!failed) {
        if (usual) CGConfigureDisplayWithDisplayMode(change, first, usual, NULL);
        CGConfigureDisplayOrigin(change, first, 0, 0);
        CGConfigureDisplayOrigin(change, number, x, y);
        failed = CGCompleteDisplayConfiguration(change, kCGConfigureForSession);
    }
    turn(0.5);
    if (failed) {
        fprintf(stderr, "macOS does not move the display (%d)\n", failed);
        return 6;
    }
    CGDisplayModeRef now = CGDisplayCopyDisplayMode(first);
    if (usual && now && (CGDisplayModeGetWidth(now) != CGDisplayModeGetWidth(usual) || CGDisplayModeGetHeight(now) != CGDisplayModeGetHeight(usual))) {
        fprintf(stderr, "macOS made the main display %zu x %zu and does not change it back\n", CGDisplayModeGetWidth(now), CGDisplayModeGetHeight(now));
        return 7;
    }
    printf("{\"id\": %u, \"scale\": %g}\n", number, scaleOf(number));
    fflush(stdout);
    dispatch_async(dispatch_get_global_queue(0, 0), ^{
        while (getchar() != EOF) {}
        exit(0);
    });
    // `display` is needed until the end.
    while (display) CFRunLoopRunInMode(kCFRunLoopDefaultMode, 1, false);
    return 0;
}

int main(int count, const char **words) {
    @autoreleasepool {
        NSApplicationLoad();
        if (count == 2 && !strcmp(words[1], "list")) {
            list();
            return 0;
        }
        if (count >= 6 && !strcmp(words[1], "make")) return make(atoi(words[2]), atoi(words[3]), atoi(words[4]), atoi(words[5]), count > 6 ? atoi(words[6]) : 1);
        fprintf(stderr, "display list | display make <width> <height> <x> <y> [2]\n");
        return 1;
    }
}
