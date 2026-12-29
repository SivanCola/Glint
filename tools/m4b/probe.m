// Diagnostic builds only. Inspect the actual AppKit tree, not the requested
// preference.
static void reportEffects(NSView *view, NSWindow *window) {
  if ([view isKindOfClass:NSClassFromString(@"NSGlassEffectView")] ||
      [view isKindOfClass:NSVisualEffectView.class]) {
    NSRect r = [view convertRect:view.bounds toView:nil];
    NSInteger style = -1;
#if __MAC_OS_X_VERSION_MAX_ALLOWED >= 260000
    if (@available(macOS 26.0, *)) {
      if ([view isKindOfClass:NSGlassEffectView.class])
        style = ((NSGlassEffectView *)view).style;
    }
#endif
    fprintf(stderr,
            "EFFECT win=%ld root=%p ptr=%p host=%s class=%s style=%ld "
            "alpha=%.2f frame=%.0f,%.0f,%.0f,%.0f\n",
            (long)window.windowNumber, window.contentView, view,
            NSStringFromClass(view.superview.class).UTF8String,
            NSStringFromClass(view.class).UTF8String, (long)style,
            view.alphaValue, r.origin.x, r.origin.y, r.size.width,
            r.size.height);
    return;
  }
  for (NSView *child in view.subviews)
    reportEffects(child, window);
}
static void reportWindows(void) {
  for (NSWindow *w in NSApp.windows) {
    if (!w.visible)
      continue;
    fprintf(stderr, "ROOT win=%ld root=%p pass=%d key=%d\n",
            (long)w.windowNumber, w.contentView, w.ignoresMouseEvents,
            w.isKeyWindow);
    reportEffects(w.contentView, w);
  }
  fputs("END-EFFECTS\n", stderr);
}
