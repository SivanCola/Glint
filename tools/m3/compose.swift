// Compose the recorded app surfaces and annotated screen geometry, never a desktop capture.
import AppKit

struct Take: Decodable {
  let title: String
  let subtitle: String
  let windows: [Shot]
}
struct Shot: Decodable {
  let name: String
  let x, y, w, h, level: Int
  init(from decoder: Decoder) throws {
    var a = try decoder.unkeyedContainer()
    name = try a.decode(String.self)
    x = try a.decode(Int.self)
    y = try a.decode(Int.self)
    w = try a.decode(Int.self)
    h = try a.decode(Int.self)
    level = try a.decode(Int.self)
  }
}
let dir = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
let frames = try JSONDecoder().decode(
  [Take].self, from: Data(contentsOf: dir.appendingPathComponent("frames.json")))
let width = 1600
let height = 1000
let mint = NSColor(srgbRed: 0.50, green: 0.92, blue: 0.81, alpha: 1)
let gray = NSColor(srgbRed: 0.69, green: 0.78, blue: 0.84, alpha: 1)
func label(
  _ text: String, _ x: CGFloat, _ y: CGFloat, _ size: CGFloat, _ c: NSColor,
  _ weight: NSFont.Weight = .medium
) {
  (text as NSString).draw(
    at: NSPoint(x: x, y: y),
    withAttributes: [.font: NSFont.systemFont(ofSize: size, weight: weight), .foregroundColor: c])
}
func box(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat, _ color: NSColor, _ r: CGFloat = 0)
{
  color.setFill()
  NSBezierPath(roundedRect: NSRect(x: x, y: y, width: w, height: h), xRadius: r, yRadius: r).fill()
}
for (i, f) in frames.enumerated() {
  autoreleasepool {
    let bmp = NSBitmapImageRep(
      bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8,
      samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
      bytesPerRow: width * 4, bitsPerPixel: 32)!
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bmp)
    NSGraphicsContext.current?.imageInterpolation = .high
    let base = NSColor(srgbRed: 0.052, green: 0.087, blue: 0.126, alpha: 1)
    let panel = NSColor(srgbRed: 0.145, green: 0.204, blue: 0.255, alpha: 1)
    box(0, 0, 1600, 1000, base)
    label("灵犀 · GLINT    /    M3", 60, 923, 22, mint, .bold)
    label("macOS    ·    原生窗口实录", 1255, 924, 20, gray)
    let dual = (130..<188).contains(i) || (214..<222).contains(i)
    if dual {
      for j in 0...1 {
        let x = 60 + CGFloat(j) * 750
        let off = j == 1 && (156..<166).contains(i)
        box(x, 185, 730, 690, off ? panel.withAlphaComponent(0.35) : panel, 24)
        label(off ? "副屏已断开" : (j == 0 ? "主屏    2×" : "副屏    1×"), x + 26, 213, 21, gray)
      }
    } else {
      box(60, 185, 1480, 690, panel, 24)
    }
    // During a size transition the WindowServer can retire a surface
    // between enumeration and capture. Use the nearest captured frame.
    var shots = f.windows
    if !(188..<196).contains(i) && (shots.isEmpty || (dual && shots.allSatisfy { $0.x < 0 })) {
      shots =
        frames.dropFirst(i + 1).first { !$0.windows.isEmpty && $0.windows.contains { $0.x >= 0 } }?
        .windows ?? shots
    }
    let hasSettings = shots.contains { $0.w == 500 && $0.h == 572 }
    for s in shots.reversed() {
      guard let image = NSImage(contentsOf: dir.appendingPathComponent(s.name)) else { continue }
      var scale: CGFloat = 1.0
      var cx: CGFloat = 800
      var cy: CGFloat = 530
      if s.w == 500 && s.h == 572 {
        cx = 490
        scale = 1.13
      } else if s.w == 370 && s.h == 468 {
        cx = 1010
        scale = 1.37
      } else if dual {
        scale = 0.83
        cx = 60 + CGFloat(s.x) * 0.845 + CGFloat(s.w) * scale / 2 + (s.x >= 864 ? 20 : 0)
        cy = 870 - CGFloat(s.y) * 0.60 - CGFloat(s.h) * scale / 2
      } else {
        if shots.count > 1 { cx = hasSettings ? 1152 : 453 }
        if hasSettings && shots.count > 2 { cy = s.x < 864 ? 685 : 378 }
        scale = min(2.0, (shots.count > 1 ? 680 : 1280) / CGFloat(s.w))
      }
      let w = CGFloat(s.w) * scale
      let h = CGFloat(s.h) * scale
      image.draw(in: NSRect(x: cx - w / 2, y: cy - h / 2, width: w, height: h))
    }
    if shots.isEmpty { label("悬浮窗已隐藏", 674, 508, 34, gray) }
    label(f.title, 62, 105, 37, .white, .semibold)
    label(f.subtitle, 62, 55, 24, gray)
    let t = i / 2
    label(String(format: "%02d:%02d    /    02:00", t / 60, t % 60), 1320, 74, 23, gray)
    box(60, 24, 1480, 4, panel)
    box(60, 24, 1480 * CGFloat(i + 1) / CGFloat(frames.count), 4, mint)
    NSGraphicsContext.current = nil
    FileHandle.standardOutput.write(Data(bytes: bmp.bitmapData!, count: width * height * 4))
  }
}
