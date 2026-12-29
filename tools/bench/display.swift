import AppKit

let screens = NSScreen.screens
print(screens.count, screens.first?.maximumFramesPerSecond ?? 0)
