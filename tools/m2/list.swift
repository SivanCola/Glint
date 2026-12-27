import AppKit

let id = Int(CommandLine.arguments[1])!
let rows =
  CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], 0) as! [[String: Any]]
for row in rows where row["kCGWindowOwnerPID"] as? Int == id {
  let b = CGRect(dictionaryRepresentation: row["kCGWindowBounds"] as! CFDictionary)!
  print(
    row["kCGWindowNumber"]!, Int(b.minX), Int(b.minY), Int(b.width), Int(b.height),
    row["kCGWindowLayer"]!)
}
