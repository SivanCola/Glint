// Controlled light/dark desktop fixture. Only the requested app window and
// this non-interactive test pattern are passed to the window server.
#import <AppKit/AppKit.h>
@interface GlintTestPattern : NSView
@property BOOL bright;
@end
@implementation GlintTestPattern
- (void)drawRect:(NSRect)dirty {
  (void)dirty;
  CGFloat l = self.bright ? .94 : .48;
  NSColor *a = [NSColor colorWithHue:.57 saturation:.68 brightness:l alpha:1];
  NSColor *b = [NSColor colorWithHue:.72 saturation:.58 brightness:l alpha:1];
  [[[NSGradient alloc] initWithStartingColor:a
                                 endingColor:b] drawInRect:self.bounds
                                                     angle:17];
  for (int i = 0; i < 3; i++) {
    NSBezierPath *arc = [NSBezierPath
        bezierPathWithOvalInRect:NSMakeRect(-160 + 140 * i, -320 + 20 * i, 490,
                                            415)];
    [[NSColor colorWithHue:(.49 + .16 * i)
                saturation:.59
                brightness:MIN(l + .19, 1)
                     alpha:.94] setFill];
    [arc fill];
    [[NSColor colorWithWhite:1 alpha:.55] setStroke];
    [arc stroke];
  }
  if (self.bright) {
    [[NSColor colorWithWhite:1 alpha:.29] setFill];
    NSRectFillUsingOperation(self.bounds, NSCompositingOperationSourceOver);
  }
}
@end
int main(int argc, char **argv) {
  @autoreleasepool {
    if (argc != 4)
      return 2;
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
    CGRect canvas = CGRectMake(atoi(argv[1]), atoi(argv[2]), 420, 160);
    NSRect frame = canvas;
    frame.origin.y =
        NSMaxY(NSScreen.screens.firstObject.frame) - NSMaxY(canvas);
    NSWindow *bg =
        [[NSWindow alloc] initWithContentRect:frame
                                    styleMask:NSWindowStyleMaskBorderless
                                      backing:NSBackingStoreBuffered
                                        defer:NO];
    bg.ignoresMouseEvents = YES;
    bg.hasShadow = NO;
    bg.level = NSFloatingWindowLevel - 1;
    GlintTestPattern *v =
        [[GlintTestPattern alloc] initWithFrame:NSMakeRect(0, 0, 420, 160)];
    bg.contentView = v;
    [bg orderFrontRegardless];
    int frameID, windowID, bright;
    puts("ready");
    fflush(stdout);
    while (scanf("%d %d %d", &frameID, &windowID, &bright) == 3)
      @autoreleasepool {
        v.bright = bright;
        [v setNeedsDisplay:YES];
        [bg displayIfNeeded];
        [[NSRunLoop currentRunLoop]
            runUntilDate:[NSDate dateWithTimeIntervalSinceNow:.025]];
        CGWindowID ids[] = {(CGWindowID)windowID, (CGWindowID)bg.windowNumber};
        CFMutableArrayRef list = CFArrayCreateMutable(NULL, 0, NULL);
        for (int i = 0; i < 2; i++)
          CFArrayAppendValue(list, (void *)(uintptr_t)ids[i]);
        CGImageRef image = CGWindowListCreateImageFromArray(
            canvas, list, kCGWindowImageBestResolution);
        CFRelease(list);
        if (!image)
          return 3;
        NSBitmapImageRep *rep =
            [[NSBitmapImageRep alloc] initWithCGImage:image];
        CGImageRelease(image);
        NSString *path =
            [NSString stringWithFormat:@"%s/%04d.png", argv[3], frameID];
        if (![[rep representationUsingType:NSBitmapImageFileTypePNG
                                properties:@{}] writeToFile:path
                                                 atomically:YES])
          return 4;
        puts("ok");
        fflush(stdout);
      }
  }
}
