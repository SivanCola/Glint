// Geometry alone cannot tell whether a transparent HUD has lost its glyphs.
import AppKit
for path in CommandLine.arguments.dropFirst() {
    autoreleasepool {
        let rep = NSBitmapImageRep(data: try! Data(contentsOf: URL(fileURLWithPath: path)))!
        let w = rep.pixelsWide, h = rep.pixelsHigh
        var clear = 0, opaque = 0
        for y in 0..<h {
            for x in 0..<w {
                let alpha = rep.colorAt(x:x,y:y)!.alphaComponent
                if alpha < 0.02 {clear += 1}
                if alpha > 0.9 {opaque += 1}
            }
        }
        let count = w*h
        // Small labels and dashes occupy much less ink than a full reading.
        let sparse = path.contains("-missing-")
        precondition(opaque > count / (sparse ? 200 : 100), "Missing text in \(path)")
        if path.contains("-minimal-") {
            precondition(clear > count/3, "Unexpected background in \(path)")
        } else {
            precondition(clear < count/8, "Missing background in \(path)")
        }
    }
}
