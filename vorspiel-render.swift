// usage: vorspiel-render IN.pdf OUTDIR FIRST LAST [SCALE_WIDTH] [y0 y1] [x0 x1]
// Pages are 1-based. SCALE_WIDTH is the pixel width a PORTRAIT page would get (landscape pages come out wider,
// at the same scale); with a crop (fractions of the displayed page) it is the pixel width of the crop instead.
import Foundation
import PDFKit
import AppKit

let a = CommandLine.arguments
let doc = PDFDocument(url: URL(fileURLWithPath: a[1]))!
let out = a[2]
let first = Int(a[3])!, last = Int(a[4])!
let width = a.count > 5 ? CGFloat(Double(a[5])!) : 1800
let y0 = a.count > 7 ? CGFloat(Double(a[6])!) : 0
let y1 = a.count > 7 ? CGFloat(Double(a[7])!) : 1
let x0 = a.count > 9 ? CGFloat(Double(a[8])!) : 0
let x1 = a.count > 9 ? CGFloat(Double(a[9])!) : 1
let cropped = a.count > 7
for n in first...min(last, doc.pageCount) {
    let page = doc.page(at: n - 1)!
    let box = page.bounds(for: .mediaBox)
    let rotated = page.rotation % 180 != 0
    let dispW = rotated ? box.height : box.width
    let dispH = rotated ? box.width : box.height
    let scale = cropped ? width / (dispW * (x1 - x0)) : width / min(dispW, dispH)
    let fullW = dispW * scale, fullH = dispH * scale
    let thumb = page.thumbnail(of: CGSize(width: fullW, height: fullH), for: .mediaBox)
    let w = Int(fullW * (x1 - x0)), h = Int(fullH * (y1 - y0))
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: w, pixelsHigh: h, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    rep.size = NSSize(width: w, height: h)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    NSColor.white.setFill()
    NSRect(x: 0, y: 0, width: w, height: h).fill()
    thumb.draw(in: NSRect(x: -fullW * x0, y: -fullH * (1 - y1), width: fullW, height: fullH))
    NSGraphicsContext.restoreGraphicsState()
    let data = rep.representation(using: .jpeg, properties: [.compressionFactor: 0.85])!
    let suffix = cropped ? "_\(a[6])" + (a.count > 9 ? "_\(a[8])" : "") : ""
    try! data.write(to: URL(fileURLWithPath: "\(out)/p\(String(format: "%03d", n))\(suffix).jpg"))
}
