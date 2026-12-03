using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using System.Runtime.InteropServices;
using System.Windows.Forms;

static class Look
{
    public static readonly string[] Glyphs = BuildGlyphs();
    public static readonly string[] HiddenPhrases = {
        "ALLTHENTICATE", "NO MORE PASSWORDS", "YOUR PHONE IS THE KEY", "FOLLOW THE WHITE RABBIT",
        "THERE'S A BETTER WAY TO LOGIN",
    };
    public static readonly string MachineName = Environment.MachineName.ToUpperInvariant();
    // Outline of the Allthenticate standalone logo, in its 341x147 viewBox.
    public const double LogoWidth = 341.0, LogoHeight = 147.0;
    public static readonly double[][] LogoPolygons = {
        new[] { 42.8, 74.6, 0, 49.7, 0.2, 99.6, 42.8, 124.5, 80.5, 146.5, 80.6, 96.6, 64.7, 87.4 },
        new[] { 298.6, 75.1, 276.7, 87.9, 260.8, 97.1, 260.8, 147.1, 298.6, 125, 341.2, 100.1, 341.3, 50.2 },
        new[] { 221.8, 69.7, 255.9, 49.8, 290.3, 69.8, 332.9, 44.8, 256, -0.1, 179.2, 44.7 },
        new[] { 213.4, 74.6, 170.8, 49.6, 85.5, -0.2, 8.5, 44.7, 51.1, 69.7, 85.6, 49.6, 251.2, 147.1, 251.2, 96.6 },
        new[] { 90.2, 96.7, 90.2, 146.6, 162.5, 104.3, 119.8, 79.3 },
    };
    public const int Levels = 12;
    public const int HeadLevel = Levels + 1;
    public const int FarTopLevel = 6;
    public const double FarFraction = 0.35;
    public const double MutationsPerCellSecond = 0.04;
    public const double LogoOnSeconds = 32.0;
    public const double LogoOffSeconds = 30.0;
    public const int LogoQuietLevel = 2;
    public const double LogoRevealSeconds = 6.0;
    public const double LogoRampStepSeconds = 0.07;

    static string[] BuildGlyphs()
    {
        var glyphs = new List<string>();
        for (int code = 0xFF66; code <= 0xFF9D; code++) glyphs.Add(((char)code).ToString());
        foreach (char c in "0123456789Z:.=*+-<>|") glyphs.Add(c.ToString());
        return glyphs.ToArray();
    }
}

/// One glyph at one brightness as opaque BGRX pixels, top row first, so repainting a cell is a row copy.
sealed class TileSet
{
    public readonly int CellW, CellH;
    readonly float fontPx;
    readonly Font font;
    readonly int[][][] glyphTiles;
    readonly Dictionary<char, int[]> letterTiles = new Dictionary<char, int[]>();

    public TileSet(float fontPx)
    {
        this.fontPx = fontPx;
        CellW = (int)Math.Round(fontPx * 0.66);
        CellH = (int)Math.Round(fontPx * 1.05);
        font = new Font("Yu Gothic", fontPx * 0.82f, FontStyle.Bold, GraphicsUnit.Pixel);
        glyphTiles = new int[Look.HeadLevel + 1][][];
        for (int level = 0; level <= Look.HeadLevel; level++) glyphTiles[level] = new int[Look.Glyphs.Length][];
    }

    public int[] Tile(int glyph, int level)
    {
        if (glyphTiles[level][glyph] == null) glyphTiles[level][glyph] = Render(Look.Glyphs[glyph], level, true);
        return glyphTiles[level][glyph];
    }

    public int[] LetterTile(char letter)
    {
        int[] tile;
        if (!letterTiles.TryGetValue(letter, out tile))
        {
            tile = Render(letter.ToString(), Look.HeadLevel, false);
            letterTiles[letter] = tile;
        }
        return tile;
    }

    /// Renders `text` as glowing head-coloured letters centred in a black `width` x `height` pixel block.
    public int[] Banner(string text, int width, int height, float letterPx)
    {
        var pixels = new int[width * height];
        using (var bitmap = new Bitmap(width, height, PixelFormat.Format32bppRgb))
        {
            using (var g = Graphics.FromImage(bitmap))
            using (var path = BannerPath(text, letterPx))
            {
                g.Clear(Color.Black);
                g.SmoothingMode = SmoothingMode.AntiAlias;
                RectangleF box = path.GetBounds();
                g.TranslateTransform((width - box.Width) / 2 - box.X, (height - box.Height) / 2 - box.Y);
                for (int pass = 4; pass >= 1; pass--)
                {
                    using (var glow = new Pen(Color.FromArgb(50, 51, 255, 102), letterPx * 0.06f * pass))
                    {
                        glow.LineJoin = LineJoin.Round;
                        g.DrawPath(glow, path);
                    }
                }
                using (var brush = new SolidBrush(Color.FromArgb(224, 255, 235))) g.FillPath(brush, path);
            }
            BitmapData data = bitmap.LockBits(
                new Rectangle(0, 0, width, height), ImageLockMode.ReadOnly, PixelFormat.Format32bppRgb);
            for (int row = 0; row < height; row++)
            {
                Marshal.Copy(IntPtr.Add(data.Scan0, row * data.Stride), pixels, row * width, width);
            }
            bitmap.UnlockBits(data);
        }
        return pixels;
    }

    /// Outline of `text` with 0.3 em tracking, so it reads as spaced capitals.
    public GraphicsPath BannerPath(string text, float letterPx)
    {
        var path = new GraphicsPath();
        using (var format = new StringFormat(StringFormat.GenericTypographic))
        {
            float x = 0;
            foreach (char c in text)
            {
                using (var letter = new GraphicsPath())
                {
                    letter.AddString(c.ToString(), font.FontFamily, (int)FontStyle.Bold, letterPx, new PointF(x, 0), format);
                    float advance = c == ' ' ? letterPx * 0.35f : letter.GetBounds().Right - x;
                    path.AddPath(letter, false);
                    x += Math.Max(advance, letterPx * 0.2f) + letterPx * 0.3f;
                }
            }
        }
        return path;
    }

    static int Channel(double value)
    {
        return (int)Math.Round(255 * Math.Max(0, Math.Min(1, value)));
    }

    int[] Render(string text, int level, bool mirrored)
    {
        var pixels = new int[CellW * CellH];
        using (var bitmap = new Bitmap(CellW, CellH, PixelFormat.Format32bppRgb))
        {
            using (var g = Graphics.FromImage(bitmap))
            {
                g.Clear(Color.Black);
                if (level > 0)
                {
                    double t = (double)level / Look.Levels;
                    Color color = level == Look.HeadLevel
                        ? Color.FromArgb(224, 255, 235)
                        : Color.FromArgb(
                            Channel(0.55 * Math.Pow(t, 4)), Channel(0.12 + 0.88 * t),
                            Channel(0.22 * t + 0.4 * Math.Pow(t, 4)));
                    g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
                    g.SmoothingMode = SmoothingMode.AntiAlias;
                    if (mirrored)
                    {
                        g.TranslateTransform(CellW, 0);
                        g.ScaleTransform(-1, 1);
                    }
                    using (var path = new GraphicsPath())
                    using (var format = new StringFormat(StringFormat.GenericTypographic))
                    {
                        path.AddString(text, font.FontFamily, (int)font.Style, font.Size, PointF.Empty, format);
                        RectangleF box = path.GetBounds();
                        g.TranslateTransform(
                            (CellW - box.Width) / 2 - box.X, (CellH - fontPx * 0.82f) / 2 - fontPx * 0.06f);
                        if (level == Look.HeadLevel)
                        {
                            for (int pass = 3; pass >= 1; pass--)
                            {
                                using (var glow = new Pen(Color.FromArgb(60, 51, 255, 102), fontPx * 0.09f * pass))
                                {
                                    glow.LineJoin = LineJoin.Round;
                                    g.DrawPath(glow, path);
                                }
                            }
                        }
                        using (var brush = new SolidBrush(color)) g.FillPath(brush, path);
                    }
                }
            }
            BitmapData data = bitmap.LockBits(
                new Rectangle(0, 0, CellW, CellH), ImageLockMode.ReadOnly, PixelFormat.Format32bppRgb);
            for (int row = 0; row < CellH; row++)
            {
                Marshal.Copy(IntPtr.Add(data.Scan0, row * data.Stride), pixels, row * CellW, CellW);
            }
            bitmap.UnlockBits(data);
        }
        return pixels;
    }
}

sealed class Drop
{
    public double Pos;
    public int Head = -1;
    public int Length;
    public int[] Fades;
}

/// Simulation for one display; Step repaints only the cells that changed.
sealed class Rain
{
    readonly int cols, rows, pixelWidth, pixelHeight;
    readonly TileSet tiles;
    readonly int[] target;
    readonly Random random = new Random();
    readonly byte[,] glyph, level;
    readonly bool[] far;
    readonly double[] speed, spawnIn;
    readonly List<Drop>[] drops;
    readonly Dictionary<int, int[]> fadeCache = new Dictionary<int, int[]>();
    readonly Dictionary<int, char> locked = new Dictionary<int, char>();
    readonly HashSet<int> nameplate = new HashSet<int>();
    readonly List<KeyValuePair<int, int[]>> namePending = new List<KeyValuePair<int, int[]>>();
    readonly List<KeyValuePair<int, char>> pending = new List<KeyValuePair<int, char>>();
    readonly HashSet<int> fading = new HashSet<int>();
    readonly HashSet<int> letters = new HashSet<int>(), quiet = new HashSet<int>();
    readonly List<int> logoPending = new List<int>();
    readonly HashSet<int> rising = new HashSet<int>(), revealed = new HashSet<int>(), dimming = new HashSet<int>();
    double messageIn, revealIn, nameRevealIn, hold, fadeIn, rampIn;
    double logoIn = 6.0;
    bool logoOn;

    /// `target` is the display as BGRX ints, top row first, `pixelWidth` per row.
    public Rain(TileSet tiles, int[] target, int pixelWidth, int pixelHeight)
    {
        this.tiles = tiles;
        this.target = target;
        this.pixelWidth = pixelWidth;
        this.pixelHeight = pixelHeight;
        cols = pixelWidth / tiles.CellW + 1;
        rows = pixelHeight / tiles.CellH + 1;
        glyph = new byte[cols, rows];
        level = new byte[cols, rows];
        far = new bool[cols];
        speed = new double[cols];
        spawnIn = new double[cols];
        drops = new List<Drop>[cols];
        for (int col = 0; col < cols; col++)
        {
            for (int row = 0; row < rows; row++) glyph[col, row] = (byte)random.Next(Look.Glyphs.Length);
            far[col] = random.NextDouble() < Look.FarFraction;
            speed[col] = far[col] ? Between(6, 13) : Between(14, 34);
            spawnIn[col] = Between(0, 4);
            drops[col] = new List<Drop>();
        }
        messageIn = Between(5, 12);
        FindLogoCells();
        PlaceNameplate();
    }

    /// Cuts the machine name, three rows tall and centred below the logo, into cell tiles that decode at start and then stay lit.
    void PlaceNameplate()
    {
        const int bandRows = 3;
        int nameRow = rows * 4 / 5;
        if (nameRow + 1 >= rows) return;
        float letterPx = tiles.CellH * bandRows * 0.7f;
        float textWidth;
        using (var path = tiles.BannerPath(Look.MachineName, letterPx)) textWidth = path.GetBounds().Width;
        if (textWidth > pixelWidth * 0.9f)
        {
            letterPx *= pixelWidth * 0.9f / textWidth;
            textWidth = pixelWidth * 0.9f;
        }
        int span = Math.Min(cols, (int)Math.Ceiling(textWidth / tiles.CellW) + 4);
        int firstCol = (cols - span) / 2, firstRow = nameRow - 1;
        int width = span * tiles.CellW, height = bandRows * tiles.CellH;
        int[] banner = tiles.Banner(Look.MachineName, width, height, letterPx);
        for (int col = 0; col < span; col++)
        {
            for (int row = 0; row < bandRows; row++)
            {
                var tile = new int[tiles.CellW * tiles.CellH];
                for (int line = 0; line < tiles.CellH; line++)
                {
                    Array.Copy(banner, (row * tiles.CellH + line) * width + col * tiles.CellW, tile, line * tiles.CellW, tiles.CellW);
                }
                namePending.Add(new KeyValuePair<int, int[]>(Key(firstCol + col, firstRow + row), tile));
            }
        }
        Shuffle(namePending);
    }

    void StepNameplate(double dt)
    {
        nameRevealIn -= dt;
        while (namePending.Count > 0 && nameRevealIn <= 0)
        {
            KeyValuePair<int, int[]> next = namePending[namePending.Count - 1];
            namePending.RemoveAt(namePending.Count - 1);
            nameplate.Add(next.Key);
            Blit(next.Key / rows, next.Key % rows, next.Value);
            nameRevealIn += 0.015;
        }
    }

    double Between(double low, double high)
    {
        return low + random.NextDouble() * (high - low);
    }

    int Key(int col, int row)
    {
        return col * rows + row;
    }

    /// Even-odd ray cast over a flat x,y list.
    static bool Inside(double[] polygon, double x, double y)
    {
        bool hit = false;
        int count = polygon.Length / 2;
        for (int index = 0; index < count; index++)
        {
            double x0 = polygon[index * 2], y0 = polygon[index * 2 + 1];
            int next = (index + 1) % count;
            double x1 = polygon[next * 2], y1 = polygon[next * 2 + 1];
            if ((y0 > y) != (y1 > y) && x < x0 + (y - y0) * (x1 - x0) / (y1 - y0)) hit = !hit;
        }
        return hit;
    }

    /// Fills `letters` with the logo scaled to the display, a little above centre, and `quiet` with its halo.
    void FindLogoCells()
    {
        if (cols < 40) return;
        double width = cols * tiles.CellW, height = rows * tiles.CellH;
        double scale = Math.Min(0.8 * width / Look.LogoWidth, 0.45 * height / Look.LogoHeight);
        double left = (width - Look.LogoWidth * scale) / 2;
        double top = height * 0.45 - Look.LogoHeight * scale / 2;
        for (int row = 0; row < rows; row++)
        {
            double y = ((row + 0.5) * tiles.CellH - top) / scale;
            if (y <= -1 || y >= Look.LogoHeight + 1) continue;
            for (int col = 0; col < cols; col++)
            {
                double x = ((col + 0.5) * tiles.CellW - left) / scale;
                foreach (double[] polygon in Look.LogoPolygons)
                {
                    if (Inside(polygon, x, y))
                    {
                        letters.Add(Key(col, row));
                        break;
                    }
                }
            }
        }
        foreach (int cell in letters)
        {
            int col = cell / rows, row = cell % rows;
            for (int dx = -1; dx <= 1; dx++)
            {
                for (int dy = -1; dy <= 1; dy++)
                {
                    int nearCol = col + dx, nearRow = row + dy;
                    if (nearCol < 0 || nearCol >= cols || nearRow < 0 || nearRow >= rows) continue;
                    if (!letters.Contains(Key(nearCol, nearRow))) quiet.Add(Key(nearCol, nearRow));
                }
            }
        }
    }

    /// Flat (distance behind the head, level) pairs at each distance where the trail's level changes.
    int[] FadeSteps(int length, int top)
    {
        int key = length * 100 + top;
        int[] steps;
        if (fadeCache.TryGetValue(key, out steps)) return steps;
        var list = new List<int>();
        int previous = -1;
        for (int distance = 1; distance <= length; distance++)
        {
            int value = (int)Math.Ceiling(top * (1 - (double)distance / length));
            if (value != previous)
            {
                list.Add(distance);
                list.Add(value);
                previous = value;
            }
        }
        steps = list.ToArray();
        fadeCache[key] = steps;
        return steps;
    }

    public void Step(double dt)
    {
        for (int col = 0; col < cols; col++) StepColumn(col, dt);
        int mutations = Math.Max(1, (int)(cols * rows * Look.MutationsPerCellSecond * dt));
        for (int i = 0; i < mutations; i++)
        {
            int col = random.Next(cols), row = random.Next(rows);
            if (level[col, row] > 0)
            {
                glyph[col, row] = (byte)random.Next(Look.Glyphs.Length);
                Put(col, row, level[col, row]);
            }
        }
        StepNameplate(dt);
        StepMessage(dt);
        if (letters.Count > 0) StepLogo(dt);
        StepFading(dt);
    }

    void StepColumn(int col, double dt)
    {
        int top = far[col] ? Look.FarTopLevel : Look.Levels;
        spawnIn[col] -= dt;
        if (spawnIn[col] <= 0)
        {
            int length = random.Next(6, Math.Max(8, (int)(rows * 0.55)) + 1);
            drops[col].Add(new Drop { Length = length, Fades = FadeSteps(length, top) });
            spawnIn[col] = length / speed[col] * Between(0.6, 1.4) + Between(0.2, 2.5);
        }
        foreach (Drop drop in drops[col])
        {
            drop.Pos += speed[col] * dt;
            while (drop.Head < (int)drop.Pos)
            {
                drop.Head++;
                Advance(col, drop, top);
            }
        }
        if (drops[col].Count > 0 && drops[col][0].Head - drops[col][0].Length >= rows) drops[col].RemoveAt(0);
    }

    void Advance(int col, Drop drop, int top)
    {
        if (drop.Head < rows)
        {
            glyph[col, drop.Head] = (byte)random.Next(Look.Glyphs.Length);
            Put(col, drop.Head, far[col] ? top : Look.HeadLevel);
        }
        for (int i = 0; i < drop.Fades.Length; i += 2)
        {
            int row = drop.Head - drop.Fades[i];
            if (row >= 0 && row < rows) Put(col, row, drop.Fades[i + 1]);
        }
    }

    void Put(int col, int row, int requested)
    {
        int value = requested;
        if (logoOn)
        {
            int cell = Key(col, row);
            if (revealed.Contains(cell)) value = Look.HeadLevel;
            else if (rising.Contains(cell)) value = Math.Max(value, level[col, row]);
            else if (quiet.Contains(cell)) value = Math.Min(value, Look.LogoQuietLevel);
        }
        Set(col, row, value);
    }

    void Set(int col, int row, int value)
    {
        level[col, row] = (byte)value;
        int cell = Key(col, row);
        if (!locked.ContainsKey(cell) && !nameplate.Contains(cell)) Blit(col, row, tiles.Tile(glyph[col, row], value));
    }

    void Blit(int col, int row, int[] tile)
    {
        int x = col * tiles.CellW, y = row * tiles.CellH;
        int width = Math.Min(tiles.CellW, pixelWidth - x), height = Math.Min(tiles.CellH, pixelHeight - y);
        if (width <= 0 || height <= 0) return;
        for (int line = 0; line < height; line++)
        {
            Array.Copy(tile, line * tiles.CellW, target, (y + line) * pixelWidth + x, width);
        }
    }

    void StepMessage(double dt)
    {
        if (pending.Count > 0)
        {
            revealIn -= dt;
            if (revealIn > 0) return;
            KeyValuePair<int, char> next = pending[pending.Count - 1];
            pending.RemoveAt(pending.Count - 1);
            locked[next.Key] = next.Value;
            Blit(next.Key / rows, next.Key % rows, tiles.LetterTile(next.Value));
            revealIn = 0.07;
            hold = 4.0;
        }
        else if (locked.Count > 0)
        {
            hold -= dt;
            if (hold > 0) return;
            var cells = new List<int>(locked.Keys);
            locked.Clear();
            foreach (int cell in cells)
            {
                Put(cell / rows, cell % rows, Look.Levels);
                fading.Add(cell);
            }
            messageIn = Between(12, 25);
        }
        else
        {
            messageIn -= dt;
            if (messageIn <= 0) StartMessage();
        }
    }

    void Shuffle<T>(List<T> list)
    {
        for (int i = list.Count - 1; i > 0; i--)
        {
            int j = random.Next(i + 1);
            T swap = list[i];
            list[i] = list[j];
            list[j] = swap;
        }
    }

    void StartMessage()
    {
        string text = Look.HiddenPhrases[random.Next(Look.HiddenPhrases.Length)];
        const int spacing = 2;
        int span = text.Length * spacing;
        if (span >= cols - 2)
        {
            messageIn = 30;
            return;
        }
        int firstCol = random.Next(1, cols - span);
        int row = random.Next(rows / 5, rows * 4 / 5 - 2);
        for (int index = 0; index < text.Length; index++)
        {
            if (text[index] == ' ') continue;
            pending.Add(new KeyValuePair<int, char>(Key(firstCol + index * spacing, row), text[index]));
        }
        Shuffle(pending);
    }

    void StepLogo(double dt)
    {
        if (logoPending.Count > 0)
        {
            int batch = Math.Max(1, (int)Math.Round(letters.Count * dt / Look.LogoRevealSeconds));
            for (int i = Math.Min(batch, logoPending.Count); i > 0; i--)
            {
                rising.Add(logoPending[logoPending.Count - 1]);
                logoPending.RemoveAt(logoPending.Count - 1);
            }
        }
        rampIn -= dt;
        if (rampIn <= 0)
        {
            rampIn = Look.LogoRampStepSeconds;
            Ramp();
        }
        logoIn -= dt;
        if (logoIn > 0) return;
        logoOn = !logoOn;
        logoIn = logoOn ? Look.LogoOnSeconds : Look.LogoOffSeconds;
        if (logoOn)
        {
            foreach (int cell in quiet)
            {
                if (level[cell / rows, cell % rows] > Look.LogoQuietLevel) dimming.Add(cell);
            }
            logoPending.AddRange(letters);
            Shuffle(logoPending);
        }
        else
        {
            var lit = new List<int>(revealed);
            foreach (int cell in rising)
            {
                if (level[cell / rows, cell % rows] > 0) lit.Add(cell);
            }
            logoPending.Clear();
            rising.Clear();
            revealed.Clear();
            dimming.Clear();
            foreach (int cell in lit)
            {
                Put(cell / rows, cell % rows, Look.Levels);
                fading.Add(cell);
            }
        }
    }

    void Ramp()
    {
        foreach (int cell in new List<int>(rising))
        {
            int col = cell / rows, row = cell % rows;
            int next = Math.Min(Look.HeadLevel, level[col, row] + 1);
            Set(col, row, next);
            if (next == Look.HeadLevel)
            {
                rising.Remove(cell);
                revealed.Add(cell);
            }
        }
        foreach (int cell in new List<int>(dimming))
        {
            int col = cell / rows, row = cell % rows;
            if (level[col, row] <= Look.LogoQuietLevel) dimming.Remove(cell);
            else Set(col, row, level[col, row] - 1);
        }
    }

    void StepFading(double dt)
    {
        fadeIn -= dt;
        if (fadeIn > 0) return;
        fadeIn = 0.1;
        foreach (int cell in new List<int>(fading))
        {
            int col = cell / rows, row = cell % rows;
            int next = Math.Max(0, level[col, row] - 1);
            Put(col, row, next);
            if (next == 0) fading.Remove(cell);
        }
    }
}

static class Native
{
    [StructLayout(LayoutKind.Sequential)]
    public struct BitmapInfoHeader
    {
        public int Size, Width, Height;
        public short Planes, BitCount;
        public int Compression, SizeImage, XPelsPerMeter, YPelsPerMeter, ClrUsed, ClrImportant;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct Rect
    {
        public int Left, Top, Right, Bottom;
    }

    [DllImport("gdi32.dll")]
    public static extern int SetDIBitsToDevice(
        IntPtr hdc, int xDest, int yDest, int width, int height, int xSrc, int ySrc, int startScan, int scanLines,
        int[] bits, ref BitmapInfoHeader info, int colorUse);

    [DllImport("user32.dll")]
    public static extern bool SetProcessDPIAware();

    [DllImport("user32.dll")]
    public static extern IntPtr SetParent(IntPtr child, IntPtr parent);

    [DllImport("user32.dll")]
    public static extern int GetWindowLong(IntPtr window, int index);

    [DllImport("user32.dll")]
    public static extern int SetWindowLong(IntPtr window, int index, int value);

    [DllImport("user32.dll")]
    public static extern bool GetClientRect(IntPtr window, out Rect rect);

    [DllImport("user32.dll")]
    public static extern bool IsWindow(IntPtr window);
}

sealed class RainSurface
{
    public readonly int Width, Height;
    public readonly int[] Pixels;
    public readonly Rain Rain;
    Native.BitmapInfoHeader header;

    public RainSurface(int width, int height)
    {
        Width = width;
        Height = height;
        Pixels = new int[width * height];
        float fontPx = Math.Max(7f, Math.Min(44f, width / 92f));
        Rain = new Rain(new TileSet(fontPx), Pixels, width, height);
        // A negative height makes the DIB top-down.
        header = new Native.BitmapInfoHeader {
            Size = Marshal.SizeOf(typeof(Native.BitmapInfoHeader)), Width = width, Height = -height, Planes = 1,
            BitCount = 32,
        };
    }

    public void Present(Graphics g)
    {
        IntPtr hdc = g.GetHdc();
        Native.SetDIBitsToDevice(hdc, 0, 0, Width, Height, 0, 0, 0, Height, Pixels, ref header, 0);
        g.ReleaseHdc(hdc);
    }

    public void SavePng(string path)
    {
        using (var bitmap = new Bitmap(Width, Height, PixelFormat.Format32bppRgb))
        {
            BitmapData data = bitmap.LockBits(
                new Rectangle(0, 0, Width, Height), ImageLockMode.WriteOnly, PixelFormat.Format32bppRgb);
            for (int row = 0; row < Height; row++)
            {
                Marshal.Copy(Pixels, row * Width, IntPtr.Add(data.Scan0, row * data.Stride), Width);
            }
            bitmap.UnlockBits(data);
            bitmap.Save(path, ImageFormat.Png);
        }
    }
}

sealed class RainForm : Form
{
    readonly bool preview;
    readonly IntPtr previewParent;
    readonly System.Diagnostics.Stopwatch clock = System.Diagnostics.Stopwatch.StartNew();
    readonly Timer timer = new Timer { Interval = 33 };
    RainSurface surface;
    Point firstMouse = Point.Empty;
    double lastFrame;

    public RainForm(Rectangle bounds, IntPtr previewParent)
    {
        this.previewParent = previewParent;
        preview = previewParent != IntPtr.Zero;
        FormBorderStyle = FormBorderStyle.None;
        StartPosition = FormStartPosition.Manual;
        BackColor = Color.Black;
        ShowInTaskbar = false;
        SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint | ControlStyles.Opaque, true);
        if (preview)
        {
            const int styleIndex = -16, child = 0x40000000;
            Native.SetParent(Handle, previewParent);
            Native.SetWindowLong(Handle, styleIndex, Native.GetWindowLong(Handle, styleIndex) | child);
            Native.Rect rect;
            Native.GetClientRect(previewParent, out rect);
            Bounds = new Rectangle(0, 0, rect.Right, rect.Bottom);
        }
        else
        {
            Bounds = bounds;
            TopMost = true;
            Cursor.Hide();
        }
        timer.Tick += delegate { Frame(); };
        timer.Start();
    }

    void Frame()
    {
        if (preview && !Native.IsWindow(previewParent))
        {
            Application.Exit();
            return;
        }
        if (ClientSize.Width <= 0 || ClientSize.Height <= 0) return;
        if (surface == null) surface = new RainSurface(ClientSize.Width, ClientSize.Height);
        double now = clock.Elapsed.TotalSeconds;
        surface.Rain.Step(Math.Min(now - lastFrame, 0.1));
        lastFrame = now;
        using (Graphics g = CreateGraphics()) surface.Present(g);
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        if (surface == null) e.Graphics.Clear(Color.Black);
        else surface.Present(e.Graphics);
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        if (!preview) Application.Exit();
    }

    protected override void OnMouseDown(MouseEventArgs e)
    {
        if (!preview) Application.Exit();
    }

    protected override void OnMouseMove(MouseEventArgs e)
    {
        if (preview) return;
        if (firstMouse.IsEmpty) firstMouse = Cursor.Position;
        Point now = Cursor.Position;
        if (Math.Abs(now.X - firstMouse.X) > 12 || Math.Abs(now.Y - firstMouse.Y) > 12) Application.Exit();
    }
}

static class Program
{
    [STAThread]
    static int Main(string[] args)
    {
        Native.SetProcessDPIAware();
        string mode = args.Length > 0 ? args[0].ToLowerInvariant() : "/c";
        if (mode == "/render") return Render(args);
        Application.EnableVisualStyles();
        if (mode.StartsWith("/p") && args.Length > 1)
        {
            Application.Run(new RainForm(Rectangle.Empty, new IntPtr(long.Parse(args[1]))));
        }
        else if (mode.StartsWith("/s"))
        {
            Form first = null;
            foreach (Screen screen in Screen.AllScreens)
            {
                var form = new RainForm(screen.Bounds, IntPtr.Zero);
                form.Show();
                if (first == null) first = form;
            }
            first.Activate();
            Application.Run();
        }
        else
        {
            MessageBox.Show("Matrix Rain has no options.", "Matrix Rain");
        }
        return 0;
    }

    /// `/render out.png seconds width height` simulates off screen and writes the last frame.
    static int Render(string[] args)
    {
        if (args.Length < 5) return 2;
        double seconds = double.Parse(args[2], System.Globalization.CultureInfo.InvariantCulture);
        var surface = new RainSurface(int.Parse(args[3]), int.Parse(args[4]));
        var clock = System.Diagnostics.Stopwatch.StartNew();
        int frames = (int)(seconds * 30);
        for (int frame = 0; frame < frames; frame++) surface.Rain.Step(1.0 / 30);
        Console.WriteLine("{0} frames, {1:F2} ms per frame", frames, clock.Elapsed.TotalMilliseconds / frames);
        surface.SavePng(args[1]);
        return 0;
    }
}
