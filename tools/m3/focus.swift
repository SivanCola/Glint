// Open fresh copies with disposable documents. No key or mouse events
// are ever sent to these host apps. The driver writes to the monitor only.
import AppKit

let root = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
let exe = URL(fileURLWithPath: CommandLine.arguments[2], isDirectory: true)
let file = URL(fileURLWithPath: CommandLine.arguments[3])
let ws = NSWorkspace.shared
let before = Set(ws.runningApplications.map { $0.processIdentifier })
let previous = ws.frontmostApplication
let cfg = NSWorkspace.OpenConfiguration()
cfg.createsNewApplicationInstance = true
cfg.addsToRecentItems = false
cfg.allowsRunningApplicationSubstitution = false
cfg.promptsUserIfNeeded = false
cfg.arguments = ["-ApplePersistenceIgnoreState", "YES"]
if file.pathExtension == "html" {
  cfg.arguments = [
    "--user-data-dir=" + root.appendingPathComponent("isolated-profile").path,
    "--no-first-run", "--no-default-browser-check", "--disable-background-networking",
    "--app=" + file.absoluteString,
  ]
}
var opened: NSRunningApplication?
var completed = false
let ready: (NSRunningApplication?, Error?) -> Void = { app, _ in
  opened = app
  completed = true
}
if file.pathExtension == "html" {
  ws.openApplication(at: exe, configuration: cfg, completionHandler: ready)
} else {
  ws.open([file], withApplicationAt: exe, configuration: cfg, completionHandler: ready)
}
func pump() { RunLoop.current.run(until: Date().addingTimeInterval(0.05)) }
let end = Date().addingTimeInterval(15)
while !completed && Date() < end { pump() }
guard let app = opened, !before.contains(app.processIdentifier),
  app.bundleURL?.lastPathComponent == exe.lastPathComponent
else { exit(2) }
func front() -> Bool { ws.frontmostApplication?.processIdentifier == app.processIdentifier }
while (!front() || !app.isFinishedLaunching) && Date() < end { pump() }
for _ in 0..<14 { pump() }
var lost = !front()
let signal = root.appendingPathComponent("ready")
let stop = root.appendingPathComponent("done")
try "ready".write(to: signal, atomically: true, encoding: .utf8)
while !FileManager.default.fileExists(atPath: stop.path) && Date() < end {
  pump()
  if !front() { lost = true }
}
if front() { previous?.activate() }
app.terminate()
for _ in 0..<40 {
  if app.isTerminated { break }
  pump()
}
print(
  exe.lastPathComponent, lost ? "focus changed" : "focus preserved",
  app.isTerminated ? "closed" : "close pending")
exit(lost ? 1 : 0)
