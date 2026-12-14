#import <AppKit/AppKit.h>
#import <Carbon/Carbon.h>
#import <ServiceManagement/ServiceManagement.h>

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
    // Check every pick, including clicks from an already running menu bar app.
    if (!CGPreflightScreenCaptureAccess()) return 0;
    @autoreleasepool {
        NSApplication *app = NSApplication.sharedApplication;
        [app setActivationPolicy:NSApplicationActivationPolicyAccessory];
        if (app.running) return circle(rgb, size, sample);
        __block int result = -1;
        dispatch_async(dispatch_get_main_queue(), ^{
            result = circle(rgb, size, sample);
            [app stop:nil];
            // stop: only takes effect after AppKit dispatches an event.
            [app postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined
                location:NSZeroPoint modifierFlags:0 timestamp:0 windowNumber:0
                context:nil subtype:0 data1:0 data2:0] atStart:YES];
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

typedef void (*PickAction)(void);

@interface UColorMenu : NSObject
@property(nonatomic, strong) NSStatusItem *item;
@property(nonatomic) PickAction pick;
@property(nonatomic) BOOL picking;
@property(nonatomic) BOOL requestedAccess;
@end

// A packaged app can use Login Items directly on Ventura and newer.
// Earlier systems and the standalone CLI use a per-user launch agent.
static NSURL *loginAgent(void) {
    return [NSURL fileURLWithPath:[NSHomeDirectory()
        stringByAppendingPathComponent:@"Library/LaunchAgents/com.github.void717doll.ucolor.plist"]];
}

static BOOL startsAtLogin(void) {
    if (@available(macOS 13.0, *)) {
        if (NSBundle.mainBundle.bundleIdentifier)
            return SMAppService.mainAppService.status == SMAppServiceStatusEnabled;
    }
    return [NSFileManager.defaultManager fileExistsAtPath:loginAgent().path];
}

@implementation UColorMenu
- (void)toggleLogin:(NSMenuItem *)sender {
    NSError *error = nil;
    BOOL enabled = startsAtLogin();
    if (@available(macOS 13.0, *)) {
        if (NSBundle.mainBundle.bundleIdentifier) {
            SMAppService *service = SMAppService.mainAppService;
            if (enabled) [service unregisterAndReturnError:&error];
            else if (service.status != SMAppServiceStatusRequiresApproval)
                [service registerAndReturnError:&error];
            if (service.status == SMAppServiceStatusRequiresApproval)
                [SMAppService openSystemSettingsLoginItems];
            if (error) [NSApp presentError:error];
            return;
        }
    }
    NSURL *url = loginAgent();
    NSFileManager *files = NSFileManager.defaultManager;
    if (enabled) {
        [files removeItemAtURL:url error:&error];
    } else if ([files createDirectoryAtURL:url.URLByDeletingLastPathComponent
            withIntermediateDirectories:YES attributes:nil error:&error]) {
        NSDictionary *agent = @{@"Label": @"com.github.void717doll.ucolor",
            @"ProgramArguments": @[NSBundle.mainBundle.executablePath, @"--tray"],
            @"RunAtLoad": @YES, @"LimitLoadToSessionType": @"Aqua"};
        [agent writeToURL:url error:&error];
    }
    if (error) [NSApp presentError:error];
}

- (void)openScreenSettings:(id)sender {
    NSURL *url = [NSURL URLWithString:@"x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"];
    [NSWorkspace.sharedWorkspace openURL:url];
}

- (void)pickColor:(id)sender {
    if (self.picking) return;
    if (!CGPreflightScreenCaptureAccess()) {
        if (self.requestedAccess) {
            [self openScreenSettings:sender];
            return;
        }
        self.requestedAccess = YES;
        if (!CGRequestScreenCaptureAccess()) {
            self.item.button.toolTip = @"Click to open Screen Recording settings for UColor";
            return;
        }
    }
    self.item.button.toolTip = @"UColor — Pick a Color";
    self.picking = YES;
    dispatch_async(dispatch_get_main_queue(), ^{
        self.pick();
        self.picking = NO;
    });
}

- (void)clicked:(NSStatusBarButton *)button {
    if (NSApp.currentEvent.type != NSEventTypeRightMouseUp &&
        !(NSApp.currentEvent.modifierFlags & NSEventModifierFlagControl)) {
        [self pickColor:button];
        return;
    }
    NSMenu *menu = [[NSMenu alloc] initWithTitle:@"UColor"];
    [menu addItemWithTitle:@"Pick a Color" action:@selector(pickColor:) keyEquivalent:@""].target = self;
    if (!CGPreflightScreenCaptureAccess()) {
        [menu addItemWithTitle:@"Screen Recording Settings…" action:@selector(openScreenSettings:) keyEquivalent:@""].target = self;
    }
    NSMenuItem *login = [menu addItemWithTitle:@"Start at Login" action:@selector(toggleLogin:) keyEquivalent:@""];
    login.target = self;
    login.state = startsAtLogin() ? NSControlStateValueOn : NSControlStateValueOff;
    [menu addItem:NSMenuItem.separatorItem];
    [menu addItemWithTitle:@"Quit UColor" action:@selector(terminate:) keyEquivalent:@"q"].target = NSApp;
    [menu popUpMenuPositioningItem:nil atLocation:NSMakePoint(0, NSMaxY(button.bounds)) inView:button];
}
@end

static OSStatus hotkeyPressed(EventHandlerCallRef next, EventRef event, void *context) {
    EventHotKeyID key;
    if (GetEventParameter(event, kEventParamDirectObject, typeEventHotKeyID,
            NULL, sizeof(key), NULL, &key) != noErr || key.signature != 'UClr' || key.id != 1)
        return eventNotHandledErr;
    [(__bridge UColorMenu *)context pickColor:nil];
    return noErr;
}

void run_menu_bar(PickAction pick) {
    @autoreleasepool {
        NSApplication *app = NSApplication.sharedApplication;
        [app setActivationPolicy:NSApplicationActivationPolicyAccessory];
        __attribute__((objc_precise_lifetime)) UColorMenu *menu = [UColorMenu new];
        menu.pick = pick;
        menu.item = [NSStatusBar.systemStatusBar statusItemWithLength:NSSquareStatusItemLength];
        NSStatusBarButton *button = menu.item.button;
        NSImage *icon = [[NSImage imageNamed:@"ucolor-tray"] copy];
        if (!icon) {
            if (@available(macOS 11.0, *)) {
                icon = [NSImage imageWithSystemSymbolName:@"eyedropper" accessibilityDescription:@"UColor"];
            }
        }
        if (icon) icon.template = YES;
        else icon = [app.applicationIconImage copy];
        icon.size = NSMakeSize(18, 18);
        button.image = icon;
        button.toolTip = @"UColor — Pick a Color";
        button.target = menu;
        button.action = @selector(clicked:);
        [button sendActionOn:NSEventMaskLeftMouseUp | NSEventMaskRightMouseUp];
        EventTypeSpec pressed = {kEventClassKeyboard, kEventHotKeyPressed};
        EventHandlerRef handler = NULL;
        EventHotKeyRef shortcut = NULL;
        if (InstallApplicationEventHandler(hotkeyPressed, 1, &pressed,
                (__bridge void *)menu, &handler) == noErr &&
            RegisterEventHotKey(kVK_ANSI_K, cmdKey | shiftKey, (EventHotKeyID){'UClr', 1},
                GetApplicationEventTarget(), 0, &shortcut) == noErr) {
            button.toolTip = @"UColor — Pick a Color (⇧⌘K)";
        }
        [app run];
        if (shortcut) UnregisterEventHotKey(shortcut);
        if (handler) RemoveEventHandler(handler);
    }
}
