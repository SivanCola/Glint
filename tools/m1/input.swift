// A separate AppKit process. Only the M1 panel and this window may be
// under a test click. No permission prompts, global hotkeys or event taps.
import AppKit
import CoreGraphics

let app = NSApplication.shared
let previous = NSWorkspace.shared.frontmostApplication
let pointer = CGEvent(source: nil)!.location
let source = CGEventSource(stateID: .hidSystemState)!
source.localEventsSuppressionInterval = 0
// Mark synthetic input to distinguish other mouse sources in the desktop session.
let marker = Int64.random(in: 100000...99_999_999)
source.userData = marker
let process = Process()
let profile = URL(fileURLWithPath: "/tmp").appendingPathComponent("check-" + UUID().uuidString)
try FileManager.default.createDirectory(
  at: profile, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
let pass = CommandLine.arguments.dropFirst(2).first == "--pass"
let conf = profile.appendingPathComponent("settings")
try "1 200 200 false true \(pass) false 94".write(to: conf, atomically: true, encoding: .utf8)

let ownPID = getpid()
var lostFocus = false
var keyChecks = 0

final class Target: NSTextView {
  var downs = 0, ups = 0, scrolls = 0
  func checkSource(_ event: NSEvent) {
    if event.cgEvent?.getIntegerValueField(.eventSourceUserData) != marker {
      stop(1, "INTERRUPTED untagged \(event.type) in test window at click \(downs)")
    }
  }
  override func scrollWheel(with event: NSEvent) {
    checkSource(event)
    scrolls += 1
  }
  override func mouseDown(with event: NSEvent) {
    checkSource(event)
    downs += 1
  }
  override func mouseUp(with event: NSEvent) {
    checkSource(event)
    ups += 1
  }
  override func keyDown(with event: NSEvent) {
    if event.keyCode == 0 { insertText("a", replacementRange: selectedRange()) }
  }
}

func stop(_ code: Int32, _ text: String) -> Never {
  print(text)
  if process.isRunning {
    process.terminate()

  }
  if app.isActive {
    CGWarpMouseCursorPosition(pointer)
    previous?.activate(options: [])
  }
  try? FileManager.default.removeItem(at: profile)
  exit(code)
}
func require(_ ok: Bool, _ why: String) {
  if !ok { stop(1, "FAIL " + why) }
}

guard CGPreflightPostEventAccess() else { stop(77, "Test process lacks event posting permission") }
guard let screen = NSScreen.screens.first, screen.frame.width >= 680, screen.frame.height >= 480
else {
  stop(77, "Test requires a primary display of at least 680 by 480 points")
}
let frame = NSRect(x: 120, y: screen.frame.height - 420, width: 540, height: 300)
let window = NSWindow(contentRect: frame, styleMask: [.titled], backing: .buffered, defer: false)
let editor = Target(frame: NSRect(origin: .zero, size: frame.size))
editor.font = .monospacedSystemFont(ofSize: 16, weight: .medium)
editor.textContainerInset = NSSize(width: 16, height: 16)
window.title = "M1 · Focus and click probe"
window.contentView = editor
window.level = NSWindow.Level(rawValue: NSWindow.Level.statusBar.rawValue - 1)
app.setActivationPolicy(.regular)
window.makeKeyAndOrderFront(nil)
window.makeFirstResponder(editor)
app.activate(ignoringOtherApps: true)
process.executableURL = URL(fileURLWithPath: CommandLine.arguments[1])
process.environment = ProcessInfo.processInfo.environment.merging([
  "RUNE_MONITOR_TEST_HOME": profile.path
]) { _, v in v }
try process.run()

func rows() -> [[String: Any]] {
  CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID)
    as? [[String: Any]] ?? []
}
func bounds(_ item: [String: Any]) -> CGRect {
  guard let raw = item[kCGWindowBounds as String] as? NSDictionary else { return .zero }
  return CGRect(dictionaryRepresentation: raw) ?? .zero
}
func panel() -> CGRect? {
  rows().filter { $0[kCGWindowOwnerPID as String] as? Int32 == process.processIdentifier }
    .map(bounds).first { abs($0.width - 260) < 1 && abs($0.height - 58) < 1 }
}
func focus() {
  require(
    !lostFocus && app.isActive && window.isKeyWindow && window.firstResponder === editor,
    "underlay lost keyboard focus")
  require(process.isRunning, "Rune process exited")
}
func checkPoint(_ p: CGPoint) {
  focus()
  let visible = rows().filter {
    bounds($0).contains(p) && ($0[kCGWindowAlpha as String] as? Double ?? 0) > 0
  }
  let owners = visible.compactMap { $0[kCGWindowOwnerPID as String] as? Int32 }
  if !owners.prefix(2).elementsEqual([process.processIdentifier, ownPID]) {
    print(
      "expected", process.processIdentifier, ownPID, "got", Array(owners.prefix(4)),
      visible.prefix(4).map { bounds($0) })
  }
  require(
    owners.prefix(2).elementsEqual([process.processIdentifier, ownPID]),
    "unexpected window at test point")
}
func send(_ kind: CGEventType, _ p: CGPoint) {
  let event = CGEvent(
    mouseEventSource: source, mouseType: kind, mouseCursorPosition: p, mouseButton: .left)!
  event.setIntegerValueField(.eventSourceUserData, value: marker)
  event.post(tap: .cghidEventTap)
}
func wait(_ ms: UInt64) async { try? await Task.sleep(nanoseconds: ms * 1_000_000) }
@MainActor func click(_ p: CGPoint) async {
  checkPoint(p)
  send(.mouseMoved, p)
  await wait(40)
  checkPoint(p)
  send(.leftMouseDown, p)
  await wait(15)
  send(.leftMouseUp, p)
  await wait(30)
  focus()
}
// Completion is a delivered Up, not a fixed delay. Never retry an event:
// duplicates and missed clicks both fail the exact count below.
@MainActor func expectClicks(_ count: Int) async {
  for _ in 0..<40 {
    if editor.ups >= count { break }
    await wait(10)
  }
  focus()
  require(
    editor.downs == count && editor.ups == count,
    "click \(count) got \(editor.downs) downs / \(editor.ups) ups")
}
@MainActor func typeKey() async {
  focus()
  for down in [true, false] {
    CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: down)!.postToPid(ownPID)
  }
  keyChecks += 1
  for _ in 0..<40 {
    if editor.string.count >= keyChecks { break }
    await wait(10)
  }
  require(editor.string.count == keyChecks, "missing keystroke \(keyChecks)")
}
@MainActor func drag(_ start: CGPoint, dx: CGFloat, dy: CGFloat) async {
  checkPoint(start)
  send(.mouseMoved, CGPoint(x: start.x + 65, y: start.y))
  await wait(100)
  send(.mouseMoved, start)
  await wait(80)
  checkPoint(start)
  send(.leftMouseDown, start)
  await wait(40)
  for i in 1...6 {
    send(
      .leftMouseDragged, CGPoint(x: start.x + dx * CGFloat(i) / 6, y: start.y + dy * CGFloat(i) / 6)
    )
    await wait(18)
  }
  send(.leftMouseUp, CGPoint(x: start.x + dx, y: start.y + dy))
  await wait(260)
  focus()
}
func detailFrame() -> CGRect? {
  rows().filter { $0[kCGWindowOwnerPID as String] as? Int32 == process.processIdentifier }
    .map(bounds).first { abs($0.width - 370) < 1 }
}
@MainActor func expectDetail(_ open: Bool) async {
  for _ in 0..<50 {
    if (detailFrame() != nil) == open { break }
    await wait(10)
  }
  focus()
  require((detailFrame() != nil) == open, "detail expected \(open)")
}
// For a click inside the dedicated detail process window, only that
// process may be at the target. It may extend beyond the text field.
@MainActor func clickPin() async {
  guard let frame = detailFrame() else { stop(1, "missing detail") }
  let point = CGPoint(x: frame.minX + 262, y: frame.minY + 25)
  require(
    rows().first { bounds($0).contains(point) }?[kCGWindowOwnerPID as String] as? Int32
      == process.processIdentifier, "pin covered")
  send(.mouseMoved, point)
  await wait(45)
  send(.leftMouseDown, point)
  await wait(20)
  send(.leftMouseUp, point)
  await wait(150)
  focus()
}
@MainActor func cancelDetailPress() async {
  guard let frame = detailFrame() else { stop(1, "missing detail") }
  let start = CGPoint(x: frame.minX + 335, y: frame.minY + 23)
  let end = CGPoint(x: frame.minX + 383, y: frame.minY - 3)
  require(
    rows().first { bounds($0).contains(start) }?[kCGWindowOwnerPID as String] as? Int32
      == process.processIdentifier, "close button covered")
  send(.mouseMoved, start)
  await wait(45)
  send(.leftMouseDown, start)
  await wait(30)
  send(.leftMouseDragged, end)
  await wait(40)
  send(.leftMouseUp, end)
  await wait(150)
  await expectDetail(true)
  print("PASS drag outside close target cancelled")
}
Task { @MainActor in
  for _ in 0..<100 {
    if panel() != nil && app.isActive { break }
    await wait(100)
  }
  await wait(400)
  guard let frame = panel() else { stop(1, "missing M1 panel") }
  require(frame.minX == 200 && frame.minY == 200, "unexpected origin")
  focus()
  let observer = NotificationCenter.default.addObserver(
    forName: NSWindow.didResignKeyNotification, object: window, queue: .main
  ) { _ in lostFocus = true }
  if pass {
    for i in 1...100 {
      await typeKey()
      let p = CGPoint(x: frame.minX + 10 + CGFloat(i % 12) * 20, y: frame.midY)
      await click(p)
      await expectClicks(i)
      if i % 10 == 0 {
        checkPoint(p)
        let wheel = CGEvent(
          scrollWheelEvent2Source: source, units: .line, wheelCount: 1, wheel1: -1, wheel2: 0,
          wheel3: 0)!
        wheel.location = p
        wheel.setIntegerValueField(.eventSourceUserData, value: marker)
        wheel.post(tap: .cghidEventTap)
        await wait(70)
      }
    }
    require(editor.scrolls == 10, "wheel count \(editor.scrolls)")
    await expectDetail(false)
    print("PASS 100/100 click-through pairs, 10/10 scrolls")
  } else {
    for i in 1...12 {
      let p = CGPoint(x: frame.minX + [30, 106, 198][i % 3], y: frame.midY)
      await click(p)
      await expectDetail(true)
      await typeKey()
      await click(p)
      await expectDetail(false)
    }
    var current = frame
    for i in 1...20 {
      let dx: CGFloat = i % 2 == 1 ? 40 : -37
      let dy: CGFloat = i % 2 == 1 ? 21 : -21
      await drag(
        CGPoint(x: current.minX + CGFloat(i % 3) * 80 + 20, y: current.midY), dx: dx, dy: dy)
      guard let moved = panel() else { stop(1, "lost panel") }
      require(
        abs(moved.minX - current.minX - dx) < 2 && abs(moved.minY - current.minY - dy) < 2,
        "drag \(i) \(current) -> \(moved)")
      await expectDetail(false)
      current = moved
      await typeKey()
    }
    let p = CGPoint(x: current.midX, y: current.midY)
    await click(p)
    await expectDetail(true)
    await cancelDetailPress()
    await clickPin()
    let saved = try! String(contentsOf: conf, encoding: .utf8)
    require(saved.contains("230 200 true"), "position or pin not saved: \(saved)")
    await drag(p, dx: 25, dy: 20)
    require(panel() == current, "pinned drag moved HUD")
    await expectDetail(false)
    await click(p)
    await expectDetail(true)
    await typeKey()
    require(editor.downs == 0 && editor.ups == 0, "leaked pointer")
    let outside = CGPoint(x: frame.minX - 35, y: frame.midY)
    require(
      rows().first { bounds($0).contains(outside) }?[kCGWindowOwnerPID as String] as? Int32
        == ownPID, "outside not safe")
    send(.mouseMoved, outside)
    await wait(40)
    send(.leftMouseDown, outside)
    await wait(20)
    send(.leftMouseUp, outside)
    await expectClicks(1)
    await expectDetail(false)
    print("PASS 12 open/close pairs, 20 drags, saved position, pin, outside click")
  }
  focus()
  NotificationCenter.default.removeObserver(observer)
  stop(0, "PASS \(keyChecks) keyboard inputs, 0 focus losses")
}
app.run()
