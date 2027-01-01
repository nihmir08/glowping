# Looks at the real window from the outside: what the debug port of the webview cannot see.
# The program runs on a hidden desktop (see `hidden.ps1`), so this looks there as well.
#   window.ps1 -Mode background|maximize|minimize|restore|shape|usage|save|messages -Id <process> [-File <path>] [-App <identifier>]
param([string]$Mode, [int]$Id, [string]$File, [string]$App)
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Diagnostics; using System.Drawing; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class Win {
  delegate bool Each(IntPtr window, IntPtr data);
  public struct Rect { public int Left, Top, Right, Bottom; }
  public struct Point2 { public int X, Y; }
  [DllImport("user32")] static extern bool EnumWindows(Each each, IntPtr data);
  [DllImport("user32")] static extern bool EnumChildWindows(IntPtr parent, Each each, IntPtr data);
  [DllImport("user32")] static extern IntPtr GetParent(IntPtr window);
  [DllImport("user32")] static extern IntPtr GetDlgItem(IntPtr dialog, int id);
  [DllImport("user32")] static extern bool PostMessage(IntPtr window, int message, IntPtr w, IntPtr l);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder name, int size);
  [DllImport("user32", CharSet = CharSet.Unicode, EntryPoint = "SendMessageW")] static extern IntPtr SendMessageText(IntPtr window, int message, IntPtr w, StringBuilder text);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr window, out int process);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32")] static extern bool ShowWindow(IntPtr window, int how);
  [DllImport("user32")] static extern bool IsZoomed(IntPtr window);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int size);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
  [DllImport("user32")] static extern bool GetClientRect(IntPtr window, out Rect rect);
  [DllImport("user32")] static extern int GetWindowLong(IntPtr window, int index);
  [DllImport("user32")] static extern IntPtr SendMessage(IntPtr window, int message, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern IntPtr WindowFromPoint(Point2 point);
  [DllImport("user32")] static extern bool PrintWindow(IntPtr window, IntPtr target, int flags);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr OpenDesktop(string name, int flags, bool inherit, uint access);
  [DllImport("user32")] static extern bool SetThreadDesktop(IntPtr desktop);
  [DllImport("user32")] public static extern bool SetProcessDPIAware();
  [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr window, int attribute, out int value, int size);
  [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr window, int attribute, out Rect value, int size);

  // The window of a process, as soon as it is really on the screen (visible and not cloaked).
  public static IntPtr Find(int id) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((window, data) => {
      int process, cloaked; GetWindowThreadProcessId(window, out process);
      var title = new StringBuilder(200);
      if (process != id || !IsWindowVisible(window) || GetWindowText(window, title, 200) == 0 || !title.ToString().EndsWith("Glowping")) return true;
      if (DwmGetWindowAttribute(window, 14, out cloaked, 4) != 0 || cloaked != 0) return true;
      found = window; return false;
    }, IntPtr.Zero);
    return found;
  }
  // Runs something on a thread that belongs to the hidden desktop.
  static string There(Func<string> look) {
    string result = null;
    var thread = new Thread(() => { try { result = SetThreadDesktop(OpenDesktop(Environment.GetEnvironmentVariable("GLOWPING_DESKTOP") ?? "GlowpingTest", 0, false, 0x10000000)) ? look() : "no desktop"; } catch (Exception e) { result = e.Message; } });
    thread.Start(); thread.Join(); return result;
  }
  public static string Show(int id, int how) { return There(() => { ShowWindow(Find(id), how); return ""; }); }
  // What the window itself paints at its edge. Mica lies behind it and is not included, so nothing may be there.
  public static string Background(int id) {
    return There(() => {
      var w = Find(id); Rect r; GetWindowRect(w, out r);
      using (var image = new Bitmap(r.Right - r.Left, r.Bottom - r.Top)) {
        using (var g = Graphics.FromImage(image)) { var target = g.GetHdc(); PrintWindow(w, target, 2); g.ReleaseHdc(target); }
        var c = image.GetPixel(12, image.Height - 60); return c.R + " " + c.G + " " + c.B;
      }
    });
  }
  // Size, place and whether it stays on top, as soon as it is visible.
  public static string Shape(int id) {
    return There(() => {
      IntPtr w = IntPtr.Zero; for (int i = 0; i < 40 && (w = Find(id)) == IntPtr.Zero; i++) Thread.Sleep(50);
      Rect r; GetWindowRect(w, out r); Rect inner; GetClientRect(w, out inner);
      var button = FindWindowEx(w, IntPtr.Zero, "GlowpingMaximize", null); Rect b; GetWindowRect(button, out b);
      return inner.Right + "x" + inner.Bottom + " at " + r.Left + "," + r.Top + ((GetWindowLong(w, -20) & 8) != 0 ? " on top" : " normal") + (IsZoomed(w) ? " maximized" : "") + (b.Right > b.Left ? "" : " no maximize button");
    });
  }
  // Types a file name into the save dialog of Windows and confirms it.
  public static string Save(int id, string file) {
    return There(() => {
      IntPtr dialog = IntPtr.Zero;
      for (int i = 0; i < 100 && dialog == IntPtr.Zero; i++) {
        Thread.Sleep(50);
        EnumWindows((window, data) => {
          int process; GetWindowThreadProcessId(window, out process); var name = new StringBuilder(50); GetClassName(window, name, 50);
          if (process == id && name.ToString() == "#32770" && IsWindowVisible(window)) dialog = window;
          return dialog == IntPtr.Zero;
        }, IntPtr.Zero);
      }
      if (dialog == IntPtr.Zero) return "no dialog";
      Thread.Sleep(500);
      IntPtr field = IntPtr.Zero;
      EnumChildWindows(dialog, (window, data) => {
        var name = new StringBuilder(50); GetClassName(window, name, 50); var parent = new StringBuilder(50); GetClassName(GetParent(window), parent, 50);
        if (name.ToString() == "Edit" && parent.ToString() == "ComboBox" && IsWindowVisible(window)) field = window;
        return field == IntPtr.Zero;
      }, IntPtr.Zero);
      if (field == IntPtr.Zero) return "no field";
      var before = new StringBuilder(300); SendMessageText(field, 0x0D, (IntPtr)300, before);
      SendMessageText(field, 0x0C, IntPtr.Zero, new StringBuilder(file));
      PostMessage(dialog, 0x111, (IntPtr)1, GetDlgItem(dialog, 1));
      return before.ToString();
    });
  }
  // Presses the maximize button the way Windows does, without touching the mouse.
  public static string Maximize(int id) {
    return There(() => {
      var w = Find(id); var button = FindWindowEx(w, IntPtr.Zero, "GlowpingMaximize", null);
      if (button == IntPtr.Zero) return "missing";
      Rect r; GetWindowRect(button, out r); var middle = new Point2 { X = (r.Left + r.Right) / 2, Y = (r.Top + r.Bottom) / 2 };
      var log = "hit " + SendMessage(button, 0x84, IntPtr.Zero, IntPtr.Zero) + ", on top " + (WindowFromPoint(middle) == button);
      for (int i = 0; i < 2; i++) { SendMessage(button, 0xA1, (IntPtr)9, IntPtr.Zero); SendMessage(button, 0xA2, (IntPtr)9, IntPtr.Zero); Thread.Sleep(500); log += ", maximized " + IsZoomed(w); }
      return log;
    });
  }
}
'@
[void][Win]::SetProcessDPIAware()

# The program together with the processes of its webview.
function Get-Family([int]$Root) {
  $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId
  $family = @($Root)
  do {
    $before = $family.Count
    $family = @($family) + @($all | Where-Object { $family -contains $_.ParentProcessId } | ForEach-Object { [int]$_.ProcessId }) | Select-Object -Unique
  } while ($family.Count -gt $before)
  $family
}

switch ($Mode) {
  'background' { [Win]::Background($Id) }
  'maximize' { [Win]::Maximize($Id) }
  'save' { [Win]::Save($Id, $File) }
  'shape' { [Win]::Shape($Id) }
  'minimize' { [Win]::Show($Id, 6) }
  'restore' { [Win]::Show($Id, 9) }
  # What is in the notification center, one line each.
  'messages' {
    [void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
    [Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory($App) | ForEach-Object { ($_.Content.GetElementsByTagName('text') | ForEach-Object { $_.InnerText }) -join ' / ' }
  }
  'usage' {
    $family = Get-Family $Id
    $time = { ($family | ForEach-Object { (Get-Process -Id $_ -ErrorAction SilentlyContinue).TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum }
    $before = & $time; Start-Sleep 10; $after = & $time
    $memory = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate | Where-Object { $family -contains $_.IDProcess } | Measure-Object WorkingSetPrivate -Sum
    '{0:n0} MB in {1} processes, {2:n1} % of one core' -f ($memory.Sum / 1MB), $memory.Count, (($after - $before) / 100)
  }
}
