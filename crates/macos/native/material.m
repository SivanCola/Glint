// Rune owns the material host, masks and ordering. Never replace the NSPanel's
// contentView: the runtime expects it to remain the original Rune view.
#import <AppKit/AppKit.h>
#include <stdbool.h>
#include <stdint.h>

enum {
  BlurAvailable = 1,
  GlassAvailable = 2,
  ReduceTransparency = 4,
  IncreaseContrast = 8
};
enum { Frosted = 2, Regular = 3, Clear = 4 };
extern void mon_material_failure(uint32_t region, uint8_t effect);
#ifdef MONITOR_DESKTOP_TEST
int materialFixture = -1, failureRegion = -1, failureEffect = -1;
#endif

static void invalidateChecks(void);

uint8_t mon_capabilities(void) {
  __block uint8_t caps = 0;
  dispatch_sync(dispatch_get_main_queue(), ^{
    invalidateChecks();
    NSWorkspace *workspace = NSWorkspace.sharedWorkspace;
    if (workspace.accessibilityDisplayShouldReduceTransparency)
      caps |= ReduceTransparency;
    if (workspace.accessibilityDisplayShouldIncreaseContrast)
      caps |= IncreaseContrast;
    if (NSClassFromString(@"NSVisualEffectView"))
      caps |= BlurAvailable;
#if __MAC_OS_X_VERSION_MAX_ALLOWED >= 260000
    if (@available(macOS 26.0, *)) {
      Class glass = NSClassFromString(@"NSGlassEffectView");
      if (glass && [glass instancesRespondToSelector:@selector(setStyle:)])
        caps |= GlassAvailable;
    }
#endif
#ifdef MONITOR_DESKTOP_TEST
    if (materialFixture >= 0)
      caps = (uint8_t)materialFixture;
#endif
  });
  return caps;
}

// Weak keys allow shared windows to close without retaining their layers.
// Region numbers 0..2 denote HUD, details, preferences. Copies start at 3.
@interface GlintMaterialState : NSObject
@property(nonatomic) uint32_t region;
@property(nonatomic) uint8_t effect;
@property(nonatomic) BOOL light, pending;
@property(nonatomic) NSUInteger revision;
@property(nonatomic, weak) NSView *applied;
@end
@implementation GlintMaterialState
- (void)copyOrdered:(NSNotification *)notification {
  // Rune reapplies a panel's input policy when ordering a hidden window in.
  NSWindow *copy = notification.object;
  if (copy.visible)
    copy.ignoresMouseEvents = YES;
}
@end

static NSMapTable<NSWindow *, GlintMaterialState *> *windows;
static void invalidateChecks(void) {
  for (GlintMaterialState *state in windows.objectEnumerator) {
    state.revision++;
    state.pending = NO;
    state.applied = nil;
  }
}
void mon_register_surface(uint32_t number, uint32_t region) {
  NSWindow *window = [NSApp windowWithWindowNumber:number];
  if (!window)
    return;
  if (!windows)
    windows = [NSMapTable weakToStrongObjectsMapTable];
  GlintMaterialState *entry = [GlintMaterialState new];
  entry.region = region;
  if (region >= 3) {
    window.ignoresMouseEvents = YES;
    [NSNotificationCenter.defaultCenter
        addObserver:entry
           selector:@selector(copyOrdered:)
               name:NSWindowDidChangeOcclusionStateNotification
             object:window];
  }
  [windows setObject:entry forKey:window];
}

static NSView *mounted(NSWindow *w, uint8_t effect) {
  Class expected = effect == Frosted ? NSVisualEffectView.class
                                     : NSClassFromString(@"NSGlassEffectView");
  for (NSView *host in w.contentView.subviews) {
    if (![NSStringFromClass(host.class) isEqualToString:@"RuneMaterialHost"])
      continue;
    for (NSView *v in host.subviews) {
      if ([v isKindOfClass:expected] && !v.hidden && v.alphaValue > 0 &&
          !NSIsEmptyRect(v.bounds))
        return v;
    }
  }
  return nil;
}

static void checkMount(NSWindow *w, GlintMaterialState *state, int attempt) {
  uint8_t effect = state.effect;
  if (effect < Frosted || effect > Clear)
    return;
  NSView *view = mounted(w, effect);
#ifdef MONITOR_DESKTOP_TEST
  if (failureRegion == (int)state.region &&
      (failureEffect == 0 || failureEffect == effect))
    view = nil;
#endif
  if (view) {
    state.pending = NO;
    if (state.applied == view)
      return;
    @try {
      view.appearance =
          [NSAppearance appearanceNamed:state.light ? NSAppearanceNameAqua
                                                    : NSAppearanceNameDarkAqua];
#if __MAC_OS_X_VERSION_MAX_ALLOWED >= 260000
      if (@available(macOS 26.0, *)) {
        if (effect != Frosted) {
          NSGlassEffectView *glass = (NSGlassEffectView *)view;
          glass.style = effect == Clear ? NSGlassEffectViewStyleClear
                                        : NSGlassEffectViewStyleRegular;
        }
      }
#endif
      state.applied = view;
      return;
    } @catch (NSException *exception) {
      mon_material_failure(state.region, effect);
      return;
    }
  }
  // A render can precede the AppKit transaction. Retry only this transition,
  // without installing a timer or polling while the app is idle.
  if (attempt < 3) {
    state.pending = YES;
    NSUInteger revision = state.revision;
    __weak NSWindow *weakWindow = w;
    dispatch_after(
        dispatch_time(DISPATCH_TIME_NOW, (attempt + 1) * 50 * NSEC_PER_MSEC),
        dispatch_get_main_queue(), ^{
          NSWindow *window = weakWindow;
          if (window && state.revision == revision)
            checkMount(window, state, attempt + 1);
        });
  } else {
    state.pending = NO;
    if (w.visible)
      mon_material_failure(state.region, effect);
  }
}

void mon_material(uint32_t region, uint8_t effect, bool light) {
  dispatch_async(dispatch_get_main_queue(), ^{
    for (NSWindow *window in windows) {
      GlintMaterialState *state = [windows objectForKey:window];
      if (state.region != region)
        continue;
      if (region >= 3 && !window.ignoresMouseEvents)
        window.ignoresMouseEvents = YES;
      if (state.effect != effect || state.light != light) {
        state.applied = nil;
        state.pending = NO;
        state.revision++;
        state.effect = effect;
        state.light = light;
      } else if (effect < Frosted || state.pending ||
                 (state.applied.window == window &&
                  state.applied.alphaValue > 0)) {
        return;
      }
      checkMount(window, state, 0);
      return;
    }
  });
}
