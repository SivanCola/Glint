// Linked ONLY into the diagnostic executable. Synthetic events never leave
// the app's NSApplication queue. The system pointer and other apps are untouched.
#import <AppKit/AppKit.h>

static void click(int width, int x, int y) {
  for (NSWindow *w in NSApp.windows) {
    NSSize size = w.frame.size;
    if (!w.visible || size.width != abs(width) || x < 0 || y < 0 ||
        x >= size.width || y >= size.height)
      continue;
    // A negative width requests the size action through the native menu.
    for (int i = 0; i < 2; i++) {
      NSEvent *e = [NSEvent mouseEventWithType:width<0? (i ? NSEventTypeRightMouseUp : NSEventTypeRightMouseDown) : i ? NSEventTypeLeftMouseUp : NSEventTypeLeftMouseDown
                                     location:NSMakePoint(x, size.height - y)
                                modifierFlags:0
                                    timestamp:NSProcessInfo.processInfo.systemUptime
                                 windowNumber:w.windowNumber
                                      context:nil
                                  eventNumber:i + 1
                                   clickCount:1
                                     pressure:i ? 0 : 1];
      [NSApp postEvent:e atStart:NO];
    }
    return;
  }
  fprintf(stderr, "No matching surface for %d %d %d\n", width, x, y);
}
__attribute__((constructor)) static void beginTest(void) {
  if (!getenv("RUNE_MONITOR_TEST_HOME")) return;
  [NSNotificationCenter.defaultCenter addObserverForName:NSMenuDidBeginTrackingNotification
    object:nil queue:nil usingBlock:^(NSNotification *note) {
      NSMenu *menu=note.object;
      if (![menu isKindOfClass:NSMenu.class] || ![menu.title isEqualToString:@"桌面监控"]) return;
      NSInteger index=[menu indexOfItemWithTitle:@"切换为 Mini 窗口"];
      if(index<0)index=[menu indexOfItemWithTitle:@"切换为标准窗口"];
      if(index<0)return;
      dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 80*NSEC_PER_MSEC),dispatch_get_main_queue(), ^{
        [menu performActionForItemAtIndex:index];
        [menu cancelTracking];
      });
    }];
  dispatch_async(dispatch_get_global_queue(QOS_CLASS_DEFAULT,0), ^{
    int w,x,y;
    while (scanf("%d %d %d", &w,&x,&y)==3) {
      dispatch_sync(dispatch_get_main_queue(), ^{click(w,x,y);});
      usleep(120000);
    }
  });
}
