import AppKit
import IOSurface
import ScreenSaver

// usage: harness <bundle> <width-points> <height-points> <seconds> <png>
let arguments = CommandLine.arguments
guard arguments.count == 6, let bundle = Bundle(path: arguments[1]), bundle.load(),
    let viewClass = bundle.principalClass as? ScreenSaverView.Type,
    let view = viewClass.init(
        frame: NSRect(x: 0, y: 0, width: Double(arguments[2])!, height: Double(arguments[3])!), isPreview: true)
else { fatalError("cannot load saver") }
let frames = Int(Double(arguments[4])! * 30)
let started = Date()
for _ in 0..<frames {
    view.animateOneFrame()
    Thread.sleep(forTimeInterval: 1.0 / 30.0)
}
let wall = Date().timeIntervalSince(started)
var usage = rusage()
getrusage(RUSAGE_SELF, &usage)
let cpu = Double(usage.ru_utime.tv_sec + usage.ru_stime.tv_sec) + Double(usage.ru_utime.tv_usec + usage.ru_stime.tv_usec) / 1e6
guard let surface = view.layer?.sublayers?.first?.contents as? IOSurface else { fatalError("no surface on layer") }
surface.lock(options: .readOnly, seed: nil)
let info = CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue
let context = CGContext(
    data: surface.baseAddress, width: surface.width, height: surface.height, bitsPerComponent: 8,
    bytesPerRow: surface.bytesPerRow, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: info)!
let png = NSBitmapImageRep(cgImage: context.makeImage()!).representation(using: .png, properties: [:])!
surface.unlock(options: .readOnly, seed: nil)
try! png.write(to: URL(fileURLWithPath: arguments[5]))
print("\(surface.width)x\(surface.height) px, \(frames) frames, cpu \(String(format: "%.1f", cpu))s over \(String(format: "%.1f", wall))s")
