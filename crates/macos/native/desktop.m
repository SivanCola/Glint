#import <AppKit/AppKit.h>
#import <ServiceManagement/ServiceManagement.h>
#import <Carbon/Carbon.h>

typedef struct { uint32_t id; double scale, x, y, w, h; } Screen;
#ifdef MONITOR_DESKTOP_TEST
int fakeDisplays;
int loginFixture;
int lightFixture = -1;
#endif
size_t mon_screens(Screen *dst, size_t max) {
  __block size_t count = 0;
  dispatch_sync(dispatch_get_main_queue(), ^{
#ifdef MONITOR_DESKTOP_TEST
    if(fakeDisplays && max>=2){
      dst[0]=(Screen){11,2,0,33,864,980};
      dst[1]=(Screen){22,1,864,33,864,980};
      count=fakeDisplays==2?2:1;
      return;
    }
#endif
    CGFloat top = NSMaxY(NSScreen.screens.firstObject.frame);
    for (NSScreen *s in NSScreen.screens) {
      if (count == max) break;
      CGDirectDisplayID number = [s.deviceDescription[@"NSScreenNumber"] unsignedIntValue];
      CFUUIDRef uuid = CGDisplayCreateUUIDFromDisplayID(number);
      uint32_t key = number;
      if (uuid) {
        CFUUIDBytes bytes = CFUUIDGetUUIDBytes(uuid);
        key = 2166136261u;
        for (size_t i=0;i<sizeof(bytes);i++)
          key = (key ^ ((unsigned char *)&bytes)[i]) * 16777619u;
        CFRelease(uuid);
      }
      NSRect f = s.visibleFrame;
      dst[count++] = (Screen){key ?: number, s.backingScaleFactor, f.origin.x,
                              top - NSMaxY(f), f.size.width, f.size.height};
    }
  });
  return count;
}

bool mon_light(void) {
  __block BOOL light = NO;
  dispatch_sync(dispatch_get_main_queue(), ^{
#ifdef MONITOR_DESKTOP_TEST
    if (lightFixture >= 0) {light=lightFixture != 0;return;}
#endif
    NSString *name = [NSApp.effectiveAppearance bestMatchFromAppearancesWithNames:
                      @[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]];
    light = [name isEqualToString:NSAppearanceNameAqua];
  });
  return light;
}

int mon_login(int request) {
#ifdef MONITOR_DESKTOP_TEST
  if(request>=0 && loginFixture!=3) loginFixture=request;
  return loginFixture==3?-1:loginFixture;
#else
  @autoreleasepool {
    if (![NSBundle.mainBundle.bundleURL.pathExtension isEqualToString:@"app"]) return -1;
    SMAppService *service = SMAppService.mainAppService;
    if (request < 0) return (int)service.status;
    NSError *error = nil;
    BOOL ok = request ? [service registerAndReturnError:&error] :
                        [service unregisterAndReturnError:&error];
    if (!ok && service.status != SMAppServiceStatusRequiresApproval) return -1;
    return (int)service.status;
  }
#endif
}

static EventHotKeyRef bindings[3];
static uint32_t chords[3];
static int bindAll(const uint32_t *keys) {
  for (int i=0;i<3;i++) {
    if (bindings[i]) UnregisterEventHotKey(bindings[i]);
    bindings[i] = NULL;
  }
  for (int i=0;i<3;i++) {
    if (!keys[i]) continue;
    if (RegisterEventHotKey(keys[i] & 255, keys[i] & (controlKey|optionKey|shiftKey|cmdKey),
        (EventHotKeyID){'Rmon', (UInt32)i+2}, GetApplicationEventTarget(),
        kEventHotKeyExclusive, &bindings[i]) != noErr) return i+1;
  }
  return 0;
}
int mon_keys(const uint32_t *keys) {
  __block int result=0;
  dispatch_sync(dispatch_get_main_queue(), ^{
    if (memcmp(chords, keys, sizeof(chords))==0) return;
    for (int i=0;i<3;i++) for (int j=0;j<i;j++)
      if (keys[i] && keys[i]==keys[j]) {result=i+1; return;}
    result=bindAll(keys);
    if (result) bindAll(chords);
    else memcpy(chords, keys, sizeof(chords));
  });
  return result;
}

// Stack windows without obscuring the menu bar, Dock or security dialogs.
void mon_policy(NSWindow *w, int flags) {
  NSWindowCollectionBehavior behavior = NSWindowCollectionBehaviorStationary |
    NSWindowCollectionBehaviorIgnoresCycle;
  if (flags & 8) behavior |= NSWindowCollectionBehaviorCanJoinAllSpaces;
  behavior |= flags & 16 ? NSWindowCollectionBehaviorFullScreenAuxiliary :
                          NSWindowCollectionBehaviorFullScreenNone;
  w.collectionBehavior = behavior;
  switch ((flags >> 6) & 3) {
    case 0: w.level = CGWindowLevelForKey(kCGDesktopIconWindowLevelKey)+1; break;
    case 1: w.level = NSNormalWindowLevel; break;
    default: w.level = NSFloatingWindowLevel; break;
  }
}
void mon_mirror(uint32_t number,double x,double y,int flags) {
  dispatch_async(dispatch_get_main_queue(), ^{
    NSWindow *w=[NSApp windowWithWindowNumber:number];
    if (!w) return;
    mon_policy(w,flags);
    w.ignoresMouseEvents=YES;
    [w setFrameTopLeftPoint:NSMakePoint(x,NSMaxY(NSScreen.screens.firstObject.frame)-y)];
  });
}
