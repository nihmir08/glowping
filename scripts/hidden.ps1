# Runs a program on a desktop of its own that nobody sees: no window pops up, nobody loses the keyboard.
# Prints the process id, waits for the program to end and passes on its exit code.
#   hidden.ps1 <program> [arguments]
param([string]$Exe, [Parameter(ValueFromRemainingArguments)][string[]]$Rest)
Add-Type -TypeDefinition @'
using System; using System.ComponentModel; using System.Runtime.InteropServices;
public static class Hidden {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Startup {
    public int Size; public string Reserved, Desktop, Title; public int X, Y, Width, Height, CharsX, CharsY, Fill, Flags; public short Show, Extra; public IntPtr ExtraData, In, Out, Error;
  }
  [StructLayout(LayoutKind.Sequential)] struct Info { public IntPtr Process, Thread; public int ProcessId, ThreadId; }
  [DllImport("user32", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateDesktop(string name, IntPtr device, IntPtr mode, int flags, uint access, IntPtr security);
  [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcess(string app, string line, IntPtr pa, IntPtr ta, bool inherit, int flags, IntPtr env, string dir, ref Startup startup, out Info info);
  [DllImport("kernel32")] static extern int WaitForSingleObject(IntPtr handle, int ms);
  [DllImport("kernel32")] static extern bool GetExitCodeProcess(IntPtr handle, out int code);
  public static int Run(string exe, string rest) {
    var name = Environment.GetEnvironmentVariable("GLOWPING_DESKTOP") ?? "GlowpingTest";
    var desktop = CreateDesktop(name, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
    if (desktop == IntPtr.Zero) throw new Win32Exception();
    var startup = new Startup { Desktop = "winsta0\\" + name }; startup.Size = Marshal.SizeOf(startup); Info info;
    if (!CreateProcess(exe, "\"" + exe + "\" " + rest, IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref startup, out info)) throw new Win32Exception();
    Console.WriteLine(info.ProcessId); Console.Out.Flush();
    WaitForSingleObject(info.Process, -1); int code; GetExitCodeProcess(info.Process, out code); return code;
  }
}
'@
exit [Hidden]::Run($Exe, ($Rest -join ' '))
