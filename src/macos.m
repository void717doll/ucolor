#import <AppKit/AppKit.h>

extern void render_preview(const uint8_t *, uint8_t *, size_t, size_t);

// Capture before showing any overlays so the lens never samples itself.
static NSArray<NSBitmapImageRep *> *snapshots(NSArray<NSScreen *> *screens) {
    NSString *pattern = [NSTemporaryDirectory() stringByAppendingPathComponent:@"ucolor.XXXXXX"];
    char *path = strdup(pattern.fileSystemRepresentation);
    if (!path || !mkdtemp(path)) { free(path); return nil; }
    NSString *directory = @(path);
    free(path);
    NSMutableArray *files = [NSMutableArray array];
    for (NSUInteger i = 0; i < screens.count; i++)
        [files addObject:[directory stringByAppendingFormat:@"/%lu.png", (unsigned long)i]];
    NSMutableArray *images = [NSMutableArray array];
    @try {
        NSTask *capture = [[NSTask alloc] init];
        capture.executableURL = [NSURL fileURLWithPath:@"/usr/sbin/screencapture"];
        capture.arguments = [@[@"-x", @"-t", @"png"] arrayByAddingObjectsFromArray:files];
        if (![capture launchAndReturnError:nil]) return nil;
        [capture waitUntilExit];
        if (capture.terminationStatus) return nil;
        for (NSString *file in files) {
            NSData *data = [NSData dataWithContentsOfFile:file];
            if (!data) return nil;
            NSBitmapImageRep *image = [NSBitmapImageRep imageRepWithData:data];
            if (!image) return nil;
            [images addObject:image];
        }
    } @finally {
        [[NSFileManager defaultManager] removeItemAtPath:directory error:nil];
    }
    return images;
}

// Only the magnifier belongs on screen. The snapshots are sampling buffers.
@interface UColorLens : NSPanel
@end

@implementation UColorLens
- (BOOL)canBecomeKeyWindow { return YES; }

// Allow the center pixel to reach the menu bar and the edges of a display.
- (NSRect)constrainFrameRect:(NSRect)frame toScreen:(NSScreen *)screen { return frame; }
@end

static NSPanel *lensPanel(NSInteger size) {
    NSPanel *panel = [[UColorLens alloc] initWithContentRect:NSMakeRect(0, 0, size, size)
        styleMask:NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel
        backing:NSBackingStoreBuffered defer:NO];
    panel.opaque = NO;
    panel.backgroundColor = NSColor.clearColor;
    panel.hasShadow = NO;
    panel.hidesOnDeactivate = NO;
    panel.releasedWhenClosed = NO;
    panel.acceptsMouseMovedEvents = YES;
    panel.level = NSScreenSaverWindowLevel;
    panel.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces |
                               NSWindowCollectionBehaviorFullScreenAuxiliary;
    panel.contentView = [[NSImageView alloc] initWithFrame:panel.contentView.bounds];
    return panel;
}

static void updateLens(NSPanel *panel, NSBitmapImageRep *image, NSRect screen,
                       NSPoint point, NSInteger sample, double *rgb) {
    NSInteger size = panel.frame.size.width;
    NSInteger x = floor((point.x - NSMinX(screen)) * image.pixelsWide / screen.size.width);
    NSInteger y = image.pixelsHigh - 1 -
        floor((point.y - NSMinY(screen)) * image.pixelsHigh / screen.size.height);
    NSMutableData *pixels = [NSMutableData dataWithLength:sample * sample * 3];
    uint8_t *dst = pixels.mutableBytes;
    for (NSInteger j = 0; j < sample; j++) {
        for (NSInteger i = 0; i < sample; i++) {
            NSInteger sx = MIN(image.pixelsWide - 1, MAX(0, x + i - sample/2));
            NSInteger sy = MIN(image.pixelsHigh - 1, MAX(0, y + j - sample/2));
            NSColor *c = [[image colorAtX:sx y:sy] colorUsingColorSpace:NSColorSpace.sRGBColorSpace];
            *dst++ = round(c.redComponent * 255);
            *dst++ = round(c.greenComponent * 255);
            *dst++ = round(c.blueComponent * 255);
        }
    }
    for (int k = 0; k < 3; k++) rgb[k] = ((uint8_t *)pixels.bytes)[sample*sample/2*3+k] / 255.0;
    NSBitmapImageRep *bitmap = [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL
        pixelsWide:size pixelsHigh:size bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES
        isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace
        bitmapFormat:0
        bytesPerRow:size*4 bitsPerPixel:32];
    render_preview(pixels.bytes, bitmap.bitmapData, size, sample);
    NSImage *lens = [[NSImage alloc] initWithSize:NSMakeSize(size, size)];
    [lens addRepresentation:bitmap];
    [(NSImageView *)panel.contentView setImage:lens];
    [panel setFrameOrigin:NSMakePoint(point.x - size/2, point.y - size/2)];
    [panel displayIfNeeded];
}

static int circle(double *rgb, NSInteger size, NSInteger sample) {
    if (@available(macOS 11.0, *)) {
        if (!CGPreflightScreenCaptureAccess() && !CGRequestScreenCaptureAccess()) return -1;
    }
    NSArray<NSScreen *> *screens = NSScreen.screens;
    NSArray<NSBitmapImageRep *> *images = snapshots(screens);
    if (!images.count) return -1;
    NSPanel *panel = lensPanel(size);
    [NSCursor hide];
    int result = 0;
    NSEvent *event = nil;
    NSPoint previous = NSZeroPoint;
    while (YES) @autoreleasepool {
        BOOL clicked = event && event.type == NSEventTypeLeftMouseDown;
        NSPoint point = clicked && event.window ?
            [event.window convertPointToScreen:event.locationInWindow] : NSEvent.mouseLocation;
        if (!panel.visible || clicked || !NSEqualPoints(point, previous)) {
            for (NSUInteger i = 0; i < screens.count; i++) {
                if (!NSPointInRect(point, screens[i].frame)) continue;
                updateLens(panel, images[i], screens[i].frame, point, sample, rgb);
                if (!panel.visible) [panel makeKeyAndOrderFront:nil];
                previous = point;
                if (clicked) result = 1;
                break;
            }
        }
        if (clicked) break;
        // A fast pointer can leave the lens between mouse-moved events.
        event = [NSApp nextEventMatchingMask:NSEventMaskAny
            untilDate:[NSDate dateWithTimeIntervalSinceNow:1.0/60]
            inMode:NSDefaultRunLoopMode dequeue:YES];
        if (!event) continue;
        if (event.type == NSEventTypeRightMouseDown ||
            (event.type == NSEventTypeKeyDown && event.keyCode == 53)) break;
        if (event.type != NSEventTypeLeftMouseDown) [NSApp sendEvent:event];
    }
    [NSCursor unhide];
    [panel close];
    return result;
}

int pick_color(double *rgb, size_t size, size_t sample) {
    @autoreleasepool {
        NSApplication *app = NSApplication.sharedApplication;
        [app setActivationPolicy:NSApplicationActivationPolicyAccessory];
        __block int result = -1;
        void (^finish)(void) = ^{
            [app stop:nil];
            // stop: only takes effect after AppKit dispatches an event.
            [app postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined
                location:NSZeroPoint modifierFlags:0 timestamp:0 windowNumber:0
                context:nil subtype:0 data1:0 data2:0] atStart:YES];
        };
        dispatch_async(dispatch_get_main_queue(), ^{
            result = circle(rgb, size, sample);
            if (result >= 0) {
                finish();
                return;
            }
            [[NSColorSampler new] showSamplerWithSelectionHandler:^(NSColor *color) {
                NSColor *sample = [color colorUsingColorSpace:NSColorSpace.sRGBColorSpace];
                if (!color) {
                    result = 0;
                } else if (sample) {
                    [sample getRed:&rgb[0] green:&rgb[1] blue:&rgb[2] alpha:NULL];
                    result = 1;
                }
                finish();
            }];
        });
        [app run];
        return result;
    }
}

int copy_color(const uint8_t *bytes, size_t length) {
    @autoreleasepool {
        NSString *text = [[NSString alloc] initWithBytes:bytes length:length
                                               encoding:NSUTF8StringEncoding];
        NSPasteboard *board = NSPasteboard.generalPasteboard;
        [board clearContents];
        return [board setString:text forType:NSPasteboardTypeString];
    }
}
