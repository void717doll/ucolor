// Exercise AppKit without capturing the desktop or displaying the panel.
#import <AppKit/AppKit.h>
#import <Carbon/Carbon.h>
#include <assert.h>

// Check registration without taking a shortcut away from a running copy.
static BOOL registered;
static OSStatus registerShortcut(UInt32 key, UInt32 modifiers, EventHotKeyID id,
        EventTargetRef target, OptionBits options, EventHotKeyRef *out) {
    assert(key == kVK_ANSI_K && modifiers == (cmdKey | shiftKey));
    assert(id.signature == 'UClr' && id.id == 1);
    registered = YES;
    return noErr;
}
#define RegisterEventHotKey registerShortcut
#define CGPreflightScreenCaptureAccess() false
static int requests;
#define CGRequestScreenCaptureAccess() (++requests, false)
#pragma clang poison NSColorSampler
#import "../src/macos.m"

static int settingsOpened;
@interface TestMenu : UColorMenu
@end
@implementation TestMenu
- (void)openScreenSettings:(id)sender { settingsOpened++; }
@end

// Rust tests cover the full circle. A single opaque pixel tests the AppKit boundary.
void render_preview(const uint8_t *rgb, uint8_t *output, size_t size, size_t sample) {
    memset(output, 0, size * size * sizeof(*output));
    size_t center = (size * size / 2) * 4;
    output[center] = output[center + 3] = 255;
}

int main(void) {
    @autoreleasepool {
        double untouched[] = {1, 2, 3};
        assert(pick_color(untouched, 255, 31) == 0);
        assert(NSApp == nil);
        assert(untouched[0] == 1 && untouched[1] == 2 && untouched[2] == 3);

        // Even with permission denied, tray startup must reach the app event loop.
        __block BOOL started = NO;
        dispatch_async(dispatch_get_main_queue(), ^{
            started = NSApp.running;
            [NSApp stop:nil];
            [NSApp postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined
                location:NSZeroPoint modifierFlags:0 timestamp:0 windowNumber:0
                context:nil subtype:0 data1:0 data2:0] atStart:YES];
        });
        run_menu_bar(NULL);
        assert(started && registered && requests == 0);
        TestMenu *menu = [TestMenu new];
        EventRef press = NULL;
        EventHotKeyID key = {'UClr', 1};
        assert(CreateEvent(NULL, kEventClassKeyboard, kEventHotKeyPressed,
            0, 0, &press) == noErr);
        assert(SetEventParameter(press, kEventParamDirectObject, typeEventHotKeyID,
            sizeof(key), &key) == noErr);
        assert(hotkeyPressed(NULL, press, (__bridge void *)menu) == noErr);
        ReleaseEvent(press);
        assert(requests == 1 && settingsOpened == 0 && !menu.picking);
        [menu pickColor:nil];
        assert(requests == 1 && settingsOpened == 1 && !menu.picking);
        assert(pick_color(untouched, 255, 31) == 0);
        assert(untouched[0] == 1 && untouched[1] == 2 && untouched[2] == 3);

        NSPanel *panel = lensPanel(255);
        assert(!panel.opaque && !panel.hasShadow);
        assert(panel.backgroundColor.alphaComponent == 0);
        assert(panel.styleMask & NSWindowStyleMaskNonactivatingPanel);
        assert(panel.collectionBehavior & NSWindowCollectionBehaviorCanJoinAllSpaces);
        assert(NSEqualSizes(panel.frame.size, NSMakeSize(255, 255)));
        NSBitmapImageRep *image = [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL
            pixelsWide:32 pixelsHigh:32 bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES
            isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:128 bitsPerPixel:32];
        memset(image.bitmapData, 255, 4096);
        memset(image.bitmapData + 15 * image.bytesPerRow + 16 * 4, 0, 3);
        double color[3];
        NSRect display = NSMakeRect(-800, 0, 800, 600);
        updateLens(panel, image, display, NSMakePoint(-400, 300), 3, color);
        assert(color[0] == 0 && color[1] == 0 && color[2] == 0);
        NSImageView *view = (NSImageView *)panel.contentView;
        NSBitmapImageRep *lens = (NSBitmapImageRep *)view.image.representations.firstObject;
        assert(lens.pixelsWide == 255 && lens.pixelsHigh == 255);
        assert([lens colorAtX:0 y:0].alphaComponent == 0);
        assert([lens colorAtX:127 y:127].alphaComponent == 1);
        [panel close];
    }
    return 0;
}
