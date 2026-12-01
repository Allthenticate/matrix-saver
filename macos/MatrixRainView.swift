import IOSurface
import QuartzCore
import ScreenSaver

@objc(MatrixRainView)
final class MatrixRainView: ScreenSaverView {
    private var surface: IOSurface?
    private var rain: Rain?
    private let rainLayer = CALayer()
    private var lastFrame = CACurrentMediaTime()

    override init?(frame: NSRect, isPreview: Bool) {
        super.init(frame: frame, isPreview: isPreview)
        animationTimeInterval = 1.0 / 30.0
        wantsLayer = true
        layer?.backgroundColor = CGColor(gray: 0, alpha: 1)
        if !isPreview {
            // legacyScreenSaver keeps animating dismissed savers (macOS 14+), so leave when the system says stop.
            DistributedNotificationCenter.default().addObserver(
                forName: Notification.Name("com.apple.screensaver.willstop"), object: nil, queue: .main
            ) { _ in exit(0) }
        }
    }

    required init?(coder: NSCoder) {
        super.init(coder: coder)
    }

    private func prepare() {
        let scale = window?.backingScaleFactor ?? NSScreen.main?.backingScaleFactor ?? 2
        let width = Int(bounds.width * scale)
        let height = Int(bounds.height * scale)
        guard width > 0, height > 0,
            let surface = IOSurface(properties: [
                .width: width, .height: height, .bytesPerElement: 4, .pixelFormat: kCVPixelFormatType_32BGRA,
            ])
        else { return }
        surface.lock(options: [], seed: nil)
        memset(surface.baseAddress, 0, surface.allocationSize)
        surface.unlock(options: [], seed: nil)
        let fontPoints = max(7, min(22, bounds.width / 92))
        rain = Rain(tiles: TileSet(fontPx: fontPoints * scale), pixelWidth: width, pixelHeight: height)
        rainLayer.frame = bounds
        rainLayer.contents = surface
        rainLayer.magnificationFilter = .nearest
        if rainLayer.superlayer == nil { layer?.addSublayer(rainLayer) }
        self.surface = surface
    }

    override func animateOneFrame() {
        if rain == nil { prepare() }
        guard let rain, let surface else { return }
        let now = CACurrentMediaTime()
        let dt = min(now - lastFrame, 0.1)
        lastFrame = now
        surface.lock(options: [], seed: nil)
        rain.step(dt: dt, pixels: surface.baseAddress, bytesPerRow: surface.bytesPerRow)
        surface.unlock(options: [], seed: nil)
        // CALayer only re-reads an IOSurface it already holds when told through this unexported selector.
        let changed = Selector(("setContentsChanged"))
        if rainLayer.responds(to: changed) {
            rainLayer.perform(changed)
        } else {
            rainLayer.contents = nil
            rainLayer.contents = surface
        }
    }

    override func draw(_ rect: NSRect) {}

    override var hasConfigureSheet: Bool { false }
}
