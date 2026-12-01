import CoreGraphics
import CoreText
import Foundation

let glyphs: [String] =
    (0xFF66...0xFF9D).compactMap { UnicodeScalar($0).map { String($0) } } + "0123456789Z:.=*+-<>|".map { String($0) }
let hiddenPhrases = [
    "ALLTHENTICATE", "NO MORE PASSWORDS", "YOUR PHONE IS THE KEY", "FOLLOW THE WHITE RABBIT",
    "THERE'S A BETTER WAY TO LOGIN",
]
// Outline of app/flutter-app/assets/icons/allthenticate_standalone_green.svg, in its 341x147 viewBox.
let logoSize = (341.0, 147.0)
let logoPolygons: [[(Double, Double)]] = [
    [(42.8, 74.6), (0, 49.7), (0.2, 99.6), (42.8, 124.5), (80.5, 146.5), (80.6, 96.6), (64.7, 87.4)],
    [(298.6, 75.1), (276.7, 87.9), (260.8, 97.1), (260.8, 147.1), (298.6, 125), (341.2, 100.1), (341.3, 50.2)],
    [(221.8, 69.7), (255.9, 49.8), (290.3, 69.8), (332.9, 44.8), (256, -0.1), (179.2, 44.7)],
    [
        (213.4, 74.6), (170.8, 49.6), (85.5, -0.2), (8.5, 44.7), (51.1, 69.7), (85.6, 49.6), (251.2, 147.1),
        (251.2, 96.6),
    ],
    [(90.2, 96.7), (90.2, 146.6), (162.5, 104.3), (119.8, 79.3)],
]
let levels = 12
let headLevel = levels + 1
let farTopLevel = 6
let farFraction = 0.35
let mutationsPerCellSecond = 0.04
let logoOnSeconds = 32.0
let logoOffSeconds = 30.0
let logoQuietLevel = 2
let logoRevealSeconds = 6.0
let logoRampStepSeconds = 0.07

struct Cell: Hashable {
    let col: Int
    let row: Int
}

private func textLine(_ text: String, font: CTFont, color: CGColor) -> CTLine {
    let attributes: [NSAttributedString.Key: Any] = [
        NSAttributedString.Key(kCTFontAttributeName as String): font,
        NSAttributedString.Key(kCTForegroundColorAttributeName as String): color,
    ]
    return CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: attributes))
}

/// One glyph at one brightness as opaque BGRX pixels, top row first, so repainting a cell is a row copy.
final class TileSet {
    let cellW: Int
    let cellH: Int
    private let fontPx: CGFloat
    private let font: CTFont
    private var glyphTiles: [[[UInt32]?]]
    private var letterTiles: [String: [UInt32]] = [:]
    private let space = CGColorSpace(name: CGColorSpace.sRGB)!

    init(fontPx: CGFloat) {
        self.fontPx = fontPx
        cellW = Int((fontPx * 0.66).rounded())
        cellH = Int((fontPx * 1.05).rounded())
        font = CTFontCreateWithName("HiraginoSans-W6" as CFString, fontPx * 0.9, nil)
        glyphTiles = Array(repeating: Array(repeating: nil, count: glyphs.count), count: headLevel + 1)
    }

    func tile(glyph: Int, level: Int) -> [UInt32] {
        if let cached = glyphTiles[level][glyph] { return cached }
        let rendered = render(glyphs[glyph], level: level, mirrored: true)
        glyphTiles[level][glyph] = rendered
        return rendered
    }

    func letterTile(_ char: String) -> [UInt32] {
        if let cached = letterTiles[char] { return cached }
        let rendered = render(char, level: headLevel, mirrored: false)
        letterTiles[char] = rendered
        return rendered
    }

    private func pixels(of ctx: CGContext) -> [UInt32] {
        let source = ctx.data!.assumingMemoryBound(to: UInt8.self)
        var out = [UInt32](repeating: 0, count: cellW * cellH)
        out.withUnsafeMutableBytes { buffer in
            for row in 0..<cellH {
                memcpy(buffer.baseAddress! + row * cellW * 4, source + row * ctx.bytesPerRow, cellW * 4)
            }
        }
        return out
    }

    private func render(_ char: String, level: Int, mirrored: Bool) -> [UInt32] {
        let info = CGImageAlphaInfo.noneSkipFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue
        let ctx = CGContext(
            data: nil, width: cellW, height: cellH, bitsPerComponent: 8, bytesPerRow: 0, space: space,
            bitmapInfo: info)!
        ctx.setFillColor(CGColor(colorSpace: space, components: [0, 0, 0, 1])!)
        ctx.fill(CGRect(x: 0, y: 0, width: cellW, height: cellH))
        guard level > 0 else { return pixels(of: ctx) }
        let t = CGFloat(level) / CGFloat(levels)
        let rgb: [CGFloat] =
            level == headLevel
            ? [0.88, 1.0, 0.92, 1] : [0.55 * pow(t, 4), 0.12 + 0.88 * t, 0.22 * t + 0.4 * pow(t, 4), 1]
        let line = textLine(char, font: font, color: CGColor(colorSpace: space, components: rgb)!)
        let box = CTLineGetBoundsWithOptions(line, [])
        if mirrored {
            ctx.translateBy(x: CGFloat(cellW), y: 0)
            ctx.scaleBy(x: -1, y: 1)
        }
        if level == headLevel {
            let glow = CGColor(colorSpace: space, components: [0.2, 1.0, 0.4, 0.9])!
            ctx.setShadow(offset: .zero, blur: fontPx * 0.2, color: glow)
        }
        ctx.textPosition = CGPoint(
            x: (CGFloat(cellW) - box.width) / 2 - box.minX, y: (CGFloat(cellH) - box.height) / 2 - box.minY)
        CTLineDraw(line, ctx)
        return pixels(of: ctx)
    }
}

/// Even-odd ray cast.
private func inside(_ polygon: [(Double, Double)], _ x: Double, _ y: Double) -> Bool {
    var hit = false
    for index in polygon.indices {
        let (x0, y0) = polygon[index]
        let (x1, y1) = polygon[(index + 1) % polygon.count]
        if (y0 > y) != (y1 > y) && x < x0 + (y - y0) * (x1 - x0) / (y1 - y0) { hit.toggle() }
    }
    return hit
}

/// (logo cells, the one-cell halo around them) for the logo scaled to the display, a little above centre.
func logoCells(cols: Int, rows: Int, cellW: Int, cellH: Int) -> (logo: Set<Cell>, quiet: Set<Cell>) {
    guard cols >= 40 else { return ([], []) }
    let width = Double(cols * cellW)
    let height = Double(rows * cellH)
    let scale = min(0.8 * width / logoSize.0, 0.45 * height / logoSize.1)
    let left = (width - logoSize.0 * scale) / 2
    let top = height * 0.45 - logoSize.1 * scale / 2
    var logo = Set<Cell>()
    for row in 0..<rows {
        let y = ((Double(row) + 0.5) * Double(cellH) - top) / scale
        guard y > -1, y < logoSize.1 + 1 else { continue }
        for col in 0..<cols {
            let x = ((Double(col) + 0.5) * Double(cellW) - left) / scale
            if logoPolygons.contains(where: { inside($0, x, y) }) { logo.insert(Cell(col: col, row: row)) }
        }
    }
    var halo = Set<Cell>()
    for cell in logo {
        for dx in -1...1 {
            for dy in -1...1 {
                let near = Cell(col: cell.col + dx, row: cell.row + dy)
                if near.col >= 0, near.col < cols, near.row >= 0, near.row < rows, !logo.contains(near) {
                    halo.insert(near)
                }
            }
        }
    }
    return (logo, halo)
}

private var fadeCache: [Int: [(distance: Int, level: Int)]] = [:]

/// (distance behind the head, level) at each distance where the trail's level changes.
private func fadeSteps(length: Int, top: Int) -> [(distance: Int, level: Int)] {
    let key = length * 100 + top
    if let cached = fadeCache[key] { return cached }
    var steps: [(distance: Int, level: Int)] = []
    var previous = -1
    for distance in 1...length {
        let level = Int((Double(top) * (1 - Double(distance) / Double(length))).rounded(.up))
        if level != previous {
            steps.append((distance, level))
            previous = level
        }
    }
    fadeCache[key] = steps
    return steps
}

private struct Drop {
    var pos = 0.0
    var head = -1
    let length: Int
    let fades: [(distance: Int, level: Int)]
}

/// Simulation for one display; `step` repaints only the cells that changed.
final class Rain {
    let cols: Int
    let rows: Int
    private let tiles: TileSet
    private let pixelWidth: Int
    private let pixelHeight: Int
    private var target: UnsafeMutableRawPointer!
    private var targetStride = 0
    private var glyph: [[UInt8]]
    private var level: [[UInt8]]
    private let far: [Bool]
    private let speed: [Double]
    private var drops: [[Drop]]
    private var spawnIn: [Double]
    private var locked: [Cell: String] = [:]
    private var pending: [(cell: Cell, char: String)] = []
    private var fading = Set<Cell>()
    private var messageIn = Double.random(in: 5...12)
    private var revealIn = 0.0
    private var hold = 0.0
    private var fadeIn = 0.0
    private let letters: Set<Cell>
    private let quiet: Set<Cell>
    private var logoOn = false
    private var logoIn = 6.0
    private var logoPending: [Cell] = []
    private var rising = Set<Cell>()
    private var revealed = Set<Cell>()
    private var dimming = Set<Cell>()
    private var rampIn = 0.0

    init(tiles: TileSet, pixelWidth: Int, pixelHeight: Int) {
        self.tiles = tiles
        self.pixelWidth = pixelWidth
        self.pixelHeight = pixelHeight
        let cols = pixelWidth / tiles.cellW + 1
        let rows = pixelHeight / tiles.cellH + 1
        self.cols = cols
        self.rows = rows
        glyph = (0..<cols).map { _ in (0..<rows).map { _ in UInt8.random(in: 0..<UInt8(glyphs.count)) } }
        level = Array(repeating: Array(repeating: 0, count: rows), count: cols)
        let far = (0..<cols).map { _ in Double.random(in: 0..<1) < farFraction }
        self.far = far
        speed = far.map { $0 ? Double.random(in: 6...13) : Double.random(in: 14...34) }
        drops = Array(repeating: [], count: cols)
        spawnIn = (0..<cols).map { _ in Double.random(in: 0...4) }
        (letters, quiet) = logoCells(cols: cols, rows: rows, cellW: tiles.cellW, cellH: tiles.cellH)
    }

    /// `pixels` is a BGRX buffer of the display, top row first, valid only for this call.
    func step(dt: Double, pixels: UnsafeMutableRawPointer, bytesPerRow: Int) {
        target = pixels
        targetStride = bytesPerRow
        for col in 0..<cols { stepColumn(col, dt) }
        let mutations = max(1, Int(Double(cols * rows) * mutationsPerCellSecond * dt))
        for _ in 0..<mutations {
            let col = Int.random(in: 0..<cols)
            let row = Int.random(in: 0..<rows)
            if level[col][row] > 0 {
                glyph[col][row] = UInt8.random(in: 0..<UInt8(glyphs.count))
                put(col, row, Int(level[col][row]))
            }
        }
        stepMessage(dt)
        if !letters.isEmpty { stepLogo(dt) }
        stepFading(dt)
        target = nil
    }

    private func stepColumn(_ col: Int, _ dt: Double) {
        let top = far[col] ? farTopLevel : levels
        spawnIn[col] -= dt
        if spawnIn[col] <= 0 {
            let length = Int.random(in: 6...max(8, Int(Double(rows) * 0.55)))
            drops[col].append(Drop(length: length, fades: fadeSteps(length: length, top: top)))
            spawnIn[col] =
                Double(length) / speed[col] * Double.random(in: 0.6...1.4) + Double.random(in: 0.2...2.5)
        }
        for index in drops[col].indices {
            drops[col][index].pos += speed[col] * dt
            while drops[col][index].head < Int(drops[col][index].pos) {
                drops[col][index].head += 1
                advance(col, drops[col][index], top)
            }
        }
        if let first = drops[col].first, first.head - first.length >= rows {
            drops[col].removeFirst()
        }
    }

    private func advance(_ col: Int, _ drop: Drop, _ top: Int) {
        if drop.head < rows {
            glyph[col][drop.head] = UInt8.random(in: 0..<UInt8(glyphs.count))
            put(col, drop.head, far[col] ? top : headLevel)
        }
        for fade in drop.fades {
            let row = drop.head - fade.distance
            if row >= 0 && row < rows { put(col, row, fade.level) }
        }
    }

    private func put(_ col: Int, _ row: Int, _ requested: Int) {
        var value = requested
        let cell = Cell(col: col, row: row)
        if logoOn {
            if revealed.contains(cell) {
                value = headLevel
            } else if rising.contains(cell) {
                value = max(value, Int(level[col][row]))
            } else if quiet.contains(cell) {
                value = min(value, logoQuietLevel)
            }
        }
        set(cell, value)
    }

    private func set(_ cell: Cell, _ value: Int) {
        level[cell.col][cell.row] = UInt8(value)
        if locked[cell] == nil {
            blit(cell.col, cell.row, tiles.tile(glyph: Int(glyph[cell.col][cell.row]), level: value))
        }
    }

    private func blit(_ col: Int, _ row: Int, _ tile: [UInt32]) {
        let x = col * tiles.cellW
        let y = row * tiles.cellH
        let width = min(tiles.cellW, pixelWidth - x)
        let height = min(tiles.cellH, pixelHeight - y)
        guard width > 0, height > 0 else { return }
        tile.withUnsafeBytes { source in
            for line in 0..<height {
                memcpy(
                    target + (y + line) * targetStride + x * 4, source.baseAddress! + line * tiles.cellW * 4,
                    width * 4)
            }
        }
    }

    private func stepMessage(_ dt: Double) {
        if !pending.isEmpty {
            revealIn -= dt
            if revealIn <= 0 {
                let next = pending.removeLast()
                locked[next.cell] = next.char
                blit(next.cell.col, next.cell.row, tiles.letterTile(next.char))
                revealIn = 0.07
                hold = 4.0
            }
        } else if !locked.isEmpty {
            hold -= dt
            if hold <= 0 {
                let cells = Array(locked.keys)
                locked.removeAll()
                for cell in cells { put(cell.col, cell.row, levels) }
                fading.formUnion(cells)
                messageIn = Double.random(in: 12...25)
            }
        } else {
            messageIn -= dt
            if messageIn <= 0 { startMessage() }
        }
    }

    private func startMessage() {
        let text = hiddenPhrases.randomElement()!
        let spacing = 2
        let span = text.count * spacing
        guard span < cols - 2 else {
            messageIn = 30
            return
        }
        let firstCol = Int.random(in: 1...(cols - span - 1))
        let row = Int.random(in: (rows / 5)...(rows * 4 / 5))
        pending = text.enumerated().compactMap { index, char in
            char == " " ? nil : (Cell(col: firstCol + index * spacing, row: row), String(char))
        }
        pending.shuffle()
    }

    private func stepLogo(_ dt: Double) {
        if !logoPending.isEmpty {
            let batch = max(1, Int((Double(letters.count) * dt / logoRevealSeconds).rounded()))
            for _ in 0..<min(batch, logoPending.count) { rising.insert(logoPending.removeLast()) }
        }
        rampIn -= dt
        if rampIn <= 0 {
            rampIn = logoRampStepSeconds
            ramp()
        }
        logoIn -= dt
        if logoIn > 0 { return }
        logoOn.toggle()
        logoIn = logoOn ? logoOnSeconds : logoOffSeconds
        if logoOn {
            dimming = quiet.filter { Int(level[$0.col][$0.row]) > logoQuietLevel }
            logoPending = letters.shuffled()
        } else {
            let lit = revealed.union(rising.filter { level[$0.col][$0.row] > 0 })
            logoPending = []
            rising = []
            revealed = []
            dimming = []
            for cell in lit { put(cell.col, cell.row, levels) }
            fading.formUnion(lit)
        }
    }

    private func ramp() {
        for cell in Array(rising) {
            let next = min(headLevel, Int(level[cell.col][cell.row]) + 1)
            set(cell, next)
            if next == headLevel {
                rising.remove(cell)
                revealed.insert(cell)
            }
        }
        for cell in Array(dimming) {
            let current = Int(level[cell.col][cell.row])
            if current <= logoQuietLevel {
                dimming.remove(cell)
            } else {
                set(cell, current - 1)
            }
        }
    }

    private func stepFading(_ dt: Double) {
        fadeIn -= dt
        if fadeIn > 0 { return }
        fadeIn = 0.1
        for cell in Array(fading) {
            let next = max(0, Int(level[cell.col][cell.row]) - 1)
            put(cell.col, cell.row, next)
            if next == 0 { fading.remove(cell) }
        }
    }
}
