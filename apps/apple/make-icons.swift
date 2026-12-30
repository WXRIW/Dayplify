// Rasterize the repository mark into Xcode's standard app icon sizes on macOS.
// Run from apps/apple with xcrun swift make-icons.swift when the mark changes.
import AppKit

let markData = try Data(contentsOf: URL(fileURLWithPath: "../../assets/branding/Mark.svg"))
let mark = NSImage(data: markData)!
let fm = FileManager.default
let metadata: [String: Any] = ["version": 1, "author": "xcode"]

func write(_ value: [String: Any], _ path: String) throws {
    try JSONSerialization.data(withJSONObject: value, options: [.prettyPrinted, .sortedKeys])
        .write(to: URL(fileURLWithPath: path))
}

for mobile in [true, false] {
    let catalog = "Icons/" + (mobile ? "iOS" : "macOS") + ".xcassets"
    let set = catalog + "/AppIcon.appiconset"
    try fm.createDirectory(atPath: set, withIntermediateDirectories: true)
    try write(["info": metadata], catalog + "/Contents.json")
    let wordmark = catalog + "/DayplifyMark.imageset"
    try fm.createDirectory(atPath: wordmark, withIntermediateDirectories: true)
    try markData.write(to: URL(fileURLWithPath: wordmark + "/Mark.svg"))
    try write(["info": metadata, "images": [["filename": "Mark.svg", "idiom": "universal"]],
               "properties": ["preserves-vector-representation": true, "template-rendering-intent": "original"]],
              wordmark + "/Contents.json")
    var entries: [[String: String]] = []
    for points in mobile ? [1024] : [16, 32, 128, 256, 512] {
        for scale in mobile ? [1] : [1, 2] {
            let n = scale * points
            let size = "\(points)x\(points)"
            let name = "Icon-\(points)@\(scale)x.png"
            let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: n, pixelsHigh: n,
                bitsPerSample: 8, samplesPerPixel: mobile ? 3 : 4, hasAlpha: !mobile,
                isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
            NSGraphicsContext.saveGraphicsState()
            NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
            let inset = mobile ? 0 : CGFloat(n) * 0.09
            let rect = CGRect(x: 0, y: 0, width: n, height: n).insetBy(dx: inset, dy: inset)
            // iOS masks an opaque square. Only the Mac tile needs its own corners and shadow.
            let radius = mobile ? 0 : rect.width * 0.225
            NSGraphicsContext.saveGraphicsState()
            if !mobile {
                let shadow = NSShadow()
                shadow.shadowColor = NSColor.black.withAlphaComponent(0.2)
                shadow.shadowBlurRadius = CGFloat(n) * 0.035
                shadow.shadowOffset = NSSize(width: 0, height: -CGFloat(n) * 0.018)
                shadow.set()
            }
            NSColor.white.setFill()
            NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius).fill()
            NSGraphicsContext.restoreGraphicsState()
            let padding = rect.width * 0.11
            mark.draw(in: rect.insetBy(dx: padding, dy: padding))
            NSGraphicsContext.restoreGraphicsState()
            try bitmap.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: set + "/" + name))
            var entry = ["idiom": mobile ? "universal" : "mac", "size": size, "filename": name]
            if mobile { entry["platform"] = "ios" } else { entry["scale"] = "\(scale)x" }
            entries.append(entry)
        }
    }
    try write(["info": metadata, "images": entries], set + "/Contents.json")
}
