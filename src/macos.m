#import <AppKit/AppKit.h>

int pick_color(double *rgb) {
    @autoreleasepool {
        NSApplication *app = NSApplication.sharedApplication;
        [app setActivationPolicy:NSApplicationActivationPolicyAccessory];
        __block int result = -1;
        dispatch_async(dispatch_get_main_queue(), ^{
            [[NSColorSampler new] showSamplerWithSelectionHandler:^(NSColor *color) {
                NSColor *sample = [color colorUsingColorSpace:NSColorSpace.sRGBColorSpace];
                if (!color) {
                    result = 0;
                } else if (sample) {
                    [sample getRed:&rgb[0] green:&rgb[1] blue:&rgb[2] alpha:NULL];
                    result = 1;
                }
                [app stop:nil];
                // stop: only takes effect after AppKit dispatches an event.
                [app postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined
                    location:NSZeroPoint modifierFlags:0 timestamp:0 windowNumber:0
                    context:nil subtype:0 data1:0 data2:0] atStart:YES];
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
