using System;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;

/// Starts the selected screen saver on Ctrl+Shift+Win+Q.
sealed class HotkeyWindow : NativeWindow
{
    const int HotkeyMessage = 0x0312, SysCommand = 0x0112, ScreenSave = 0xF140;
    const uint Control = 0x2, Shift = 0x4, Win = 0x8, NoRepeat = 0x4000;

    [DllImport("user32.dll")]
    static extern bool RegisterHotKey(IntPtr window, int id, uint modifiers, uint key);

    [DllImport("user32.dll")]
    static extern IntPtr GetDesktopWindow();

    [DllImport("user32.dll")]
    static extern bool PostMessage(IntPtr window, int message, IntPtr wParam, IntPtr lParam);

    public bool Register()
    {
        CreateHandle(new CreateParams());
        return RegisterHotKey(Handle, 1, Control | Shift | Win | NoRepeat, (uint)Keys.Q);
    }

    protected override void WndProc(ref Message m)
    {
        if (m.Msg == HotkeyMessage)
        {
            // Through the desktop window Windows starts the saver itself, so "on resume, display logon screen" applies.
            PostMessage(GetDesktopWindow(), SysCommand, new IntPtr(ScreenSave), IntPtr.Zero);
        }
        base.WndProc(ref m);
    }

    [STAThread]
    static int Main()
    {
        bool first;
        using (new Mutex(true, "Local\\MatrixRainSaverHotkey", out first))
        {
            if (!first) return 0;
            if (!new HotkeyWindow().Register()) return 1;
            Application.Run();
        }
        return 0;
    }
}
