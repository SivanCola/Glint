#include <mach/mach.h>
// Linked ONLY into the diagnostic executable. Synthetic events never leave
// the app's NSApplication queue. The system pointer and other apps are untouched.
#import <AppKit/AppKit.h>

#include "../m4b/probe.m"
extern int fakeDisplays,loginFixture,lightFixture,materialFixture,failureRegion,failureEffect;
static void click(int width, int x, int y) {
  if (!notify) return;
  // Negative codes other than the native menu gesture are test-only fixtures.
  if (width==-1){notify(x,y,0);return;}
  if (width==-2){fakeDisplays=x;notify(Resize,0,0);return;}
  if (width==-3){loginFixture=x;return;}
  if (width==-4){
    NSEvent *e=[NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint
        modifierFlags:(NSEventModifierFlags)y timestamp:NSProcessInfo.processInfo.systemUptime
        windowNumber:prefs.windowNumber context:nil characters:@"m" charactersIgnoringModifiers:@"m"
        isARepeat:NO keyCode:x];
    [NSApp postEvent:e atStart:NO];return;
  }
  // Post separate phases so tests can observe previews before release.
  if (width >= -10 && width <= -8) {
    NSEventType type = width == -8 ? NSEventTypeLeftMouseDown :
                       width == -9 ? NSEventTypeLeftMouseDragged : NSEventTypeLeftMouseUp;
    NSEvent *e = [NSEvent mouseEventWithType:type
        location:NSMakePoint(x, prefs.frame.size.height - y) modifierFlags:0
        timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:prefs.windowNumber
        context:nil eventNumber:-7-width clickCount:1 pressure:width == -10 ? 0 : 1];
    [NSApp postEvent:e atStart:NO];
    return;
  }
  if(width==-5){
    [hud setFrameTopLeftPoint:NSMakePoint(x,top()-y)];
    reportPosition(); return;
  }
  if(width==-12){ materialFixture=x; notify(SystemAppearance,0,0); return; }
  if(width==-13){ failureRegion=x;failureEffect=y;notify(SystemAppearance,0,0);return; }
  if(width==-11){ reportWindows(); return; }
  if(width==-7){ lightFixture=x; notify(SystemAppearance,0,0); return; }
  if(width==-6){
    fprintf(stderr,"POLICY level=%ld all=%d full=%d pass=%d login=%d\n",(long)hud.level,
      !!(hud.collectionBehavior & NSWindowCollectionBehaviorCanJoinAllSpaces),
      !!(hud.collectionBehavior & NSWindowCollectionBehaviorFullScreenAuxiliary),
      hud.ignoresMouseEvents,loginFixture);return;
  }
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
  if (!getenv("GLINT_TEST_HOME")) return;
  [NSNotificationCenter.defaultCenter addObserverForName:NSMenuDidBeginTrackingNotification
    object:nil queue:nil usingBlock:^(NSNotification *note) {
      NSMenu *menu=note.object;
      if (![menu isKindOfClass:NSMenu.class] || ![menu.title isEqualToString:@"灵犀 · Glint"]) return;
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

// Read this process's right names only. Release both kernel-allocated arrays.
int mon_test_ports(void) {
  mach_port_name_array_t names;
  mach_port_type_array_t types;
  mach_msg_type_number_t n = 0, m = 0;
  mach_port_t task = mach_task_self();
  if (mach_port_names(task, &names, &n, &types, &m) != KERN_SUCCESS) return -1;
  vm_deallocate(task, (vm_address_t)names, n * sizeof(*names));
  vm_deallocate(task, (vm_address_t)types, m * sizeof(*types));
  return (int)n;
}
