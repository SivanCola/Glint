// A separate AppKit process. Only the M0 panel and this window may be
// under a test click. No permission prompts, global hotkeys or event taps.
import AppKit
import CoreGraphics

let app = NSApplication.shared
let previous = NSWorkspace.shared.frontmostApplication
let pointer = CGEvent(source: nil)!.location
let source = CGEventSource(stateID: .hidSystemState)!
source.localEventsSuppressionInterval = 0
let process = Process()
let pipe = Pipe()
let ownPID = getpid()
var lostFocus = false
var keyChecks = 0

final class Target: NSTextView {
  var downs = 0, ups = 0
  override func mouseDown(with event: NSEvent) { downs += 1 }
  override func mouseUp(with event: NSEvent) { ups += 1 }
  override func keyDown(with event: NSEvent) {
    if event.keyCode == 0 { insertText("a", replacementRange: selectedRange()) }
  }
}

func stop(_ code: Int32, _ text: String) -> Never {
  print(text)
  if process.isRunning {
    pipe.fileHandleForWriting.write(Data("quit\n".utf8))
    pipe.fileHandleForWriting.closeFile()
  }
  if app.isActive {
    CGWarpMouseCursorPosition(pointer)
    previous?.activate(options: [])
  }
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
window.title = "M0 · Focus and click probe"
window.contentView = editor
window.level = NSWindow.Level(rawValue: NSWindow.Level.statusBar.rawValue - 1)
app.setActivationPolicy(.regular)
window.makeKeyAndOrderFront(nil)
window.makeFirstResponder(editor)
app.activate(ignoringOtherApps: true)
process.executableURL = URL(fileURLWithPath: CommandLine.arguments[1])
process.arguments = ["200", "200"]
process.standardInput = pipe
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
    .map(bounds).first { abs($0.width - 260) < 1 && abs($0.height - 50) < 1 }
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
  CGEvent(mouseEventSource: source, mouseType: kind, mouseCursorPosition: p, mouseButton: .left)!
    .post(tap: .cghidEventTap)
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
func control(_ command: String) {
  pipe.fileHandleForWriting.write(Data((command + "\n").utf8))
}
Task { @MainActor in
  for _ in 0..<100 {
    if panel() != nil && app.isActive { break }
    await wait(100)
  }
  await wait(500)
  guard let frame = panel() else { stop(1, "no native 260 x 50 overlay") }
  focus()
  print("native panel \(frame) in separate process")
  let observer = NotificationCenter.default.addObserver(
    forName: NSWindow.didResignKeyNotification,
    object: window, queue: .main
  ) { _ in lostFocus = true }
  for i in 1...100 {
    await typeKey()
    await click(CGPoint(x: frame.minX + 45 + CGFloat(i % 12) * 12, y: frame.midY))
    await expectClicks(i)
  }
  print("PASS 100/100 down and up pairs, 100/100 keyboard inputs")
  var current = frame
  for i in 1...20 {
    let dx: CGFloat = i % 2 == 1 ? 48 : -45
    let dy: CGFloat = i % 2 == 1 ? 18 : -18
    await drag(CGPoint(x: current.minX + 20, y: current.midY), dx: dx, dy: dy)
    guard let next = panel() else { stop(1, "panel disappeared") }
    require(
      abs(next.minX - current.minX - dx) < 2 && abs(next.minY - current.minY - dy) < 2,
      "drag \(i) (downs \(editor.downs), ups \(editor.ups)) \(current) -> \(next)")
    require(editor.downs == 100 && editor.ups == 100, "drag leaked \(i)")
    await typeKey()
    current = next
  }
  print("PASS 20/20 native drags, no leaked clicks")
  let grip = CGPoint(x: current.minX + 20, y: current.midY)
  await click(CGPoint(x: current.maxX - 30, y: current.midY))
  await wait(150)
  require(editor.downs == 100, "lock leaked")
  require(panel() == current, "locked panel moved from \(current) to \(String(describing:panel()))")
  await click(grip)
  await expectClicks(101)
  print("PASS click through original grip after 150 ms lock settle, position preserved")
  control("hide")
  await wait(350)
  require(panel() == nil, "hide failed")
  control("reopen")
  await wait(450)
  guard let back = panel() else { stop(1, "reopen failed") }
  require(back == current, "reopen lost position")
  await drag(CGPoint(x: back.minX + 20, y: back.midY), dx: 48, dy: 18)
  require(
    abs((panel()?.minX ?? 0) - back.minX - 48) < 2 && editor.downs == 101 && editor.ups == 101,
    "unlock failed")
  await typeKey()
  focus()
  NotificationCenter.default.removeObserver(observer)
  stop(0, "PASS lock, hidden, reopened, editable; \(keyChecks) keystrokes, 0 key-window losses")
}
app.run()
