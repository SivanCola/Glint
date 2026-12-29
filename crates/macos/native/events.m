// Rune supplies the views. This adapter deals only with AppKit positioning,
// pointer delivery and OS commands on the main thread.
#import <AppKit/AppKit.h>
#import <Carbon/Carbon.h>
typedef void (*Notify)(int, double, double);
static Notify notify;
static NSWindow *hud, *detail, *prefs;
static id outside;
static BOOL fixed, snap, tracking, moved, cancelled, showingDetails,
    passThrough, mini;
static NSPoint startMouse, startOrigin;
static EventHotKeyRef escapeKey;
static int recording=-1;
extern void mon_policy(NSWindow *,int);
void mon_record(int slot) { dispatch_async(dispatch_get_main_queue(), ^{ recording=slot; }); }
enum {
  Click = 1,
  Moved,
  Dismiss,
  ToggleFixed,
  Pass,
  Hide,
  Preferences,
  Quit,
  Reopen,
  Sleep,
  Wake,
  Resize,
  SystemAppearance,
  FixedHint,
  DetailClick,
  Shortcut,
  Escape,
  More,
  DetailDown,
  ToggleMini, Space, ToggleVisible, TogglePass, Recorded, MaterialFailure
};
extern void mon_register_surface(uint32_t number, uint32_t region);
void mon_material_failure(uint32_t region, uint8_t effect) {
    if (notify) notify(MaterialFailure, region, effect);
}
static const OSType signature = 'Rmon';
static CGFloat top(void) { return NSMaxY(NSScreen.screens.firstObject.frame); }

static NSScreen *atPoint(NSPoint p) {
  for (NSScreen *s in NSScreen.screens) if (NSPointInRect(p,s.frame)) return s;
  return hud.screen ?: NSScreen.screens.firstObject;
}
static NSPoint constrained(NSPoint p, NSSize size, BOOL magnet, NSScreen *s) {
  NSRect f = s.visibleFrame;
  CGFloat x0 = NSMinX(f) + 12, y0 = NSMinY(f) + 12;
  CGFloat x1 = NSMaxX(f) - size.width - 12, y1 = NSMaxY(f) - size.height - 12;
  CGFloat pad = magnet ? 12 : 0;
  p.x = p.x <= x0 + pad ? x0 : p.x >= x1 - pad ? x1 : p.x;
  p.y = p.y <= y0 + pad ? y0 : p.y >= y1 - pad ? y1 : p.y;
  return NSMakePoint(round(p.x), round(p.y));
}
static void reportPosition(void) {
  NSRect r = hud.frame;
  notify(Moved, r.origin.x, top() - NSMaxY(r));
}
static void watchEscape(void) {
  if (tracking || showingDetails) {
    if (!escapeKey)
      RegisterEventHotKey(kVK_Escape, 0, (EventHotKeyID){signature, 1},
                          GetApplicationEventTarget(), 0, &escapeKey);
  } else if (escapeKey) {
    UnregisterEventHotKey(escapeKey);
    escapeKey = NULL;
  }
}
static void cancelTop(void) {
  if (tracking) {
    cancelled = YES;
    [hud setFrameOrigin:startOrigin];
  } else
    notify(Escape, 0, 0);
}
static OSStatus hotkey(EventHandlerCallRef next, EventRef event,
                       void *context) {
  (void)next;
  (void)context;
  EventHotKeyID key = {0};
  if (GetEventParameter(event, kEventParamDirectObject, typeEventHotKeyID, NULL,
                        sizeof(key), NULL, &key) ||
      key.signature != signature)
    return eventNotHandledErr;
  if (key.id == 1)
    cancelTop();
  else
    notify(key.id==2 ? Shortcut : key.id==3 ? ToggleVisible : TogglePass, 0, 0);
  return noErr;
}
@interface GlintActions : NSObject
@end
@implementation GlintActions
- (void)performAction:(NSMenuItem *)item {
  notify((int)item.tag, 0, 0);
}
@end
static void menuAt(NSPoint point) {
  NSMenu *menu = [[NSMenu alloc] initWithTitle:@"灵犀 · Glint"];
  GlintActions *target = [GlintActions new];
  NSArray *titles = @[
    @"系统概览", mini ? @"切换为标准窗口" : @"切换为 Mini 窗口", fixed ? @"允许拖动" : @"固定位置", @"鼠标穿透", @"隐藏悬浮窗",
    @"悬浮窗设置…", @"退出灵犀 · Glint"
  ];
  int codes[] = {More, ToggleMini, ToggleFixed, Pass, Hide, Preferences, Quit};
  for (int i = 0; i < 7; i++) {
    if (i == 1 || i == 5 || i == 6)
      [menu addItem:NSMenuItem.separatorItem];
    NSMenuItem *item = [menu addItemWithTitle:titles[i]
                                       action:@selector(performAction:)
                                keyEquivalent:@""];
    item.target = target;
    item.tag = codes[i];
  }
  [menu popUpMenuPositioningItem:nil atLocation:point inView:nil];
}
static NSEvent *localEvent(NSEvent *event) {
  NSWindow *w = event.window;
  NSEventType type = event.type;
  if (type == NSEventTypeKeyDown) {
    if (recording >= 0 && w == prefs) {
      int slot=recording;
      recording=-1;
      NSEventModifierFlags f=event.modifierFlags;
      uint32_t mods = ((f&NSEventModifierFlagControl)?controlKey:0) |
        ((f&NSEventModifierFlagCommand)?cmdKey:0) |
        ((f&NSEventModifierFlagOption)?optionKey:0) |
        ((f&NSEventModifierFlagShift)?shiftKey:0);
      notify(Recorded,slot,event.keyCode==kVK_Escape?0:(mods ? mods|event.keyCode : 255));
      return nil;
    }
    if (event.keyCode == kVK_Escape &&
        (w == prefs || showingDetails || tracking)) {
      cancelTop();
      return nil;
    }
    return event;
  }
  if (type == NSEventTypeRightMouseDown ||
      (type == NSEventTypeLeftMouseDown &&
       (event.modifierFlags & NSEventModifierFlagControl))) {
    if (w == hud || w == detail) {
      tracking = NO;
      watchEscape();
      menuAt(NSEvent.mouseLocation);
      return nil;
    }
  }
  // A HUD can lose its mouse-up while being moved or removed on a
  // display change. Never let that old drag capture a new settings click.
  if (tracking && w != hud && type == NSEventTypeLeftMouseDown) {
    tracking = NO;
    watchEscape();
  }
  if (w == detail && !tracking) {
    if (type == NSEventTypeLeftMouseDown || type == NSEventTypeLeftMouseUp)
      notify(type == NSEventTypeLeftMouseDown ? DetailDown : DetailClick,
             event.locationInWindow.x,
             w.frame.size.height - event.locationInWindow.y);
    return nil;
  }
  if (w != hud && !tracking) {
    if (type == NSEventTypeLeftMouseDown && showingDetails)
      notify(Dismiss, 0, 0);
    return event;
  }
  NSPoint point = NSEvent.mouseLocation;
  if (type == NSEventTypeLeftMouseDown) {
    startMouse = point;
    startOrigin = hud.frame.origin;
    tracking = YES;
    moved = NO;
    cancelled = NO;
    watchEscape();
  } else if (tracking && (type == NSEventTypeLeftMouseDragged ||
                          type == NSEventTypeLeftMouseUp)) {
    CGFloat dx = point.x - startMouse.x, dy = point.y - startMouse.y;
    if (!moved && hypot(dx, dy) > 5) {
      moved = YES;
      notify(Dismiss, 0, 0);
    }
    if (!cancelled && moved && !fixed) {
      NSPoint dest = NSMakePoint(startOrigin.x + dx, startOrigin.y + dy);
      [hud setFrameOrigin:constrained(dest, hud.frame.size,
                                      snap && type == NSEventTypeLeftMouseUp,atPoint(point))];
    }
    if (type == NSEventTypeLeftMouseUp) {
      tracking = NO;
      watchEscape();
      if (!cancelled) {
        if (!moved)
          notify(Click, event.locationInWindow.x,
                 hud.frame.size.height - event.locationInWindow.y);
        else if (fixed)
          notify(FixedHint, 0, 0);
        else
          reportPosition();
      }
    }
  }
  return nil;
}

// Called on the AppKit main thread by Rune's window creation hook.
void mon_attach(int role, int number, Notify callback) {
  notify = callback;
  NSWindow *w = [NSApp windowWithWindowNumber:number];
  if (!w) {
    NSLog(@"Glint: missing window %d", number);
    return;
  }
  mon_register_surface(number,role);
  w.animationBehavior = NSWindowAnimationBehaviorNone;
  w.hidesOnDeactivate = NO;
  w.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces |
      NSWindowCollectionBehaviorFullScreenAuxiliary |
      NSWindowCollectionBehaviorIgnoresCycle;
  if (role == 1) {
    detail = w;
    return;
  }
  if (role == 2) {
    prefs = w;
    return;
  }
  hud = w;
  // Rune restores its original hit-testing policy when a hidden NSPanel
  // orders in. Reapply our user preference after that ordering transition.
  [NSNotificationCenter.defaultCenter
      addObserverForName:NSWindowDidChangeOcclusionStateNotification
                  object:hud
                   queue:NSOperationQueue.mainQueue
              usingBlock:^(NSNotification *n) {
                (void)n;
                if (hud.visible)
                  hud.ignoresMouseEvents = passThrough;
              }];
  NSEventMask mask = NSEventMaskLeftMouseDown | NSEventMaskLeftMouseDragged |
                     NSEventMaskLeftMouseUp | NSEventMaskRightMouseDown |
                     NSEventMaskKeyDown;
  [NSEvent addLocalMonitorForEventsMatchingMask:mask
                                        handler:^NSEvent *(NSEvent *e) {
                                          return localEvent(e);
                                        }];
  EventTypeSpec keyEvent = {kEventClassKeyboard, kEventHotKeyPressed};
  InstallApplicationEventHandler(hotkey, 1, &keyEvent, NULL, NULL);
  NSNotificationCenter *nc = NSWorkspace.sharedWorkspace.notificationCenter;
  [nc addObserverForName:NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification object:nil
      queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n) {
        (void)n; notify(SystemAppearance,0,0);
      }];
  [nc addObserverForName:NSWorkspaceActiveSpaceDidChangeNotification object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n) {
    (void)n; notify(Space,0,0);
  }];
  [NSDistributedNotificationCenter.defaultCenter addObserverForName:@"AppleInterfaceThemeChangedNotification" object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n) {
    (void)n; notify(SystemAppearance,0,0);
  }];
  for (NSString *name in @[NSWorkspaceSessionDidResignActiveNotification,NSWorkspaceSessionDidBecomeActiveNotification,NSWorkspaceScreensDidSleepNotification,NSWorkspaceScreensDidWakeNotification]) {
    [nc addObserverForName:name object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n) {
      BOOL off=[n.name isEqual:NSWorkspaceSessionDidResignActiveNotification] || [n.name isEqual:NSWorkspaceScreensDidSleepNotification];
      notify(off?Sleep:Wake, [n.name isEqual:NSWorkspaceSessionDidResignActiveNotification] || [n.name isEqual:NSWorkspaceSessionDidBecomeActiveNotification]?1:2,0);
    }];
  }
  for (NSString *name in @[@"com.apple.screenIsLocked",@"com.apple.screenIsUnlocked"]) {
    [NSDistributedNotificationCenter.defaultCenter addObserverForName:name object:nil queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n) {
      notify([n.name isEqual:@"com.apple.screenIsLocked"]?Sleep:Wake,3,0);
    }];
  }
  [nc addObserverForName:NSWorkspaceWillSleepNotification
                  object:nil
                   queue:NSOperationQueue.mainQueue
              usingBlock:^(NSNotification *n) {
                (void)n;
                notify(Sleep, 0, 0);
              }];
  [nc addObserverForName:NSWorkspaceDidWakeNotification
                  object:nil
                   queue:NSOperationQueue.mainQueue
              usingBlock:^(NSNotification *n) {
                (void)n;
                notify(Wake, 0, 0);
              }];
  [NSNotificationCenter.defaultCenter
      addObserverForName:NSApplicationDidChangeScreenParametersNotification
                  object:nil
                   queue:NSOperationQueue.mainQueue
              usingBlock:^(NSNotification *n) {
                (void)n;
                notify(Resize, 0, 0);
              }];
}

void mon_apply(double x, double y, double width, double height, int flags) {
  dispatch_async(dispatch_get_main_queue(), ^{
    fixed = (flags & 1) != 0;
    mini = (flags & 32) != 0;

    mon_policy(hud,flags);
    mon_policy(detail,flags);
    detail.level=NSFloatingWindowLevel+1;
    prefs.level=NSFloatingWindowLevel+2;
    NSRect r=NSMakeRect(x,top()-y-height,width,height);
    if (!NSEqualRects(hud.frame,r)) [hud setFrame:r display:YES];
    snap = (flags & 2) != 0;
    passThrough = (flags & 4) != 0;
    hud.ignoresMouseEvents = passThrough;
#ifdef MONITOR_DESKTOP_TEST
    if(getenv("M3_RECORD")) hud.ignoresMouseEvents=YES;
#endif
    if (passThrough && tracking) {
      tracking = NO;
      watchEscape();
    }
  });
}
void mon_detail(int active) {
  dispatch_async(dispatch_get_main_queue(), ^{
    showingDetails = active != 0;
    watchEscape();
    if (active) {
      NSScreen *s=hud.screen ?: NSScreen.screens.firstObject;
      NSRect h = hud.frame, f = s.visibleFrame;
      NSSize d = detail.frame.size;
      NSPoint p =
          NSMakePoint(NSMidX(h) - d.width / 2, NSMinY(h) - d.height - 9);
      if (p.y < NSMinY(f) + 12) {
        p.y = NSMaxY(h) + 9;
        if (p.y + d.height > NSMaxY(f) - 12) {
          p.x = NSMidX(h) > NSMidX(f) ? NSMinX(h) - d.width - 9 : NSMaxX(h) + 9;
          p.y = NSMidY(h) - d.height / 2;
        }
      }
      [detail setFrameOrigin:constrained(p, d, NO,s)];
#ifdef MONITOR_DESKTOP_TEST
      // Unattended measurement must neither obstruct other applications
      // nor close the measured surface when another application receives a click.
      if (getenv("GLINT_PASSIVE_DETAIL")) {
        detail.ignoresMouseEvents = YES;
        detail.level = hud.level;
        return;
      }
#endif
      if (!outside)
        outside = [NSEvent
            addGlobalMonitorForEventsMatchingMask:NSEventMaskLeftMouseDown |
                                                  NSEventMaskRightMouseDown
                                          handler:^(NSEvent *event) {
                                            (void)event;
                                            notify(Dismiss, 0, 0);
                                          }];
    } else if (outside) {
      [NSEvent removeMonitor:outside];
      outside = nil;
    }
  });
}
void mon_preferences(void) {
  dispatch_async(dispatch_get_main_queue(), ^{
    NSScreen *s=hud.screen ?: NSScreen.screens.firstObject;
    NSRect f=s.visibleFrame;
    NSSize size=prefs.frame.size;
    NSPoint p=NSMakePoint(NSMidX(f)-size.width/2,NSMidY(f)-size.height/2);
    if (NSIntersectsRect(NSMakeRect(p.x,p.y,size.width,size.height),hud.frame))
      p.x=NSMidX(hud.frame)<NSMidX(f)?NSMaxX(f)-size.width-24:NSMinX(f)+24;
    [prefs setFrameOrigin:constrained(p,size,NO,s)];
#ifdef MONITOR_DESKTOP_TEST
    if (getenv("M3_RECORD") || getenv("M3_PASSIVE_PREFS")) {
      prefs.ignoresMouseEvents=YES;
      [prefs orderFrontRegardless];
      return;
    }
#endif
    [NSApp activateIgnoringOtherApps:YES];
    [prefs makeKeyAndOrderFront:nil];
  });
}
void mon_menu(void) {
  dispatch_async(dispatch_get_main_queue(), ^{
    menuAt(NSEvent.mouseLocation);
  });
}

#ifdef MONITOR_DESKTOP_TEST
#include "../../../tools/m3/input.m"
#endif
