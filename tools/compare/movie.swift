import AVFoundation
import AVKit
import AppKit

// A muted looping local movie at desktop level. Never take focus.
let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let player = AVQueuePlayer()
let item = AVPlayerItem(url: URL(fileURLWithPath: CommandLine.arguments[1]))
let loop = AVPlayerLooper(player: player, templateItem: item)
let view = AVPlayerView(frame: NSRect(x: 0, y: 0, width: 420, height: 160))
view.controlsStyle = .none
view.player = player
let panel = NSPanel(
  contentRect: view.frame, styleMask: [.nonactivatingPanel, .borderless],
  backing: .buffered, defer: false)
panel.level = .init(rawValue: Int(CGWindowLevelForKey(.desktopIconWindow)) + 2)
panel.contentView = view
panel.ignoresMouseEvents = true
panel.hidesOnDeactivate = false
panel.orderFrontRegardless()
player.isMuted = true
player.play()
Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { _ in
  print(loop.loopCount, player.currentTime().seconds)
  fflush(stdout)
}
app.run()
