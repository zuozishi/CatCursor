# Validates only the test instance. No simulated global mouse or key events.
[CmdletBinding()]
param (
    [string]$Executable = "$PSScriptRoot\..\target\release\catcursor.exe",
    [switch]$TestPointer,
    [switch]$TestTray,
    [switch]$ExerciseUI,
    [switch]$CheckWatchdog
)
if ($CheckWatchdog) { $TestPointer = $true }
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath $Executable).ProviderPath
$review = [System.IO.Path]::GetFullPath("$PSScriptRoot\..\target\review")
[void][System.IO.Directory]::CreateDirectory($review)
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class CatTest {
    [StructLayout(LayoutKind.Sequential)]
    public struct Rect {public int L,T,R,B;}
    [StructLayout(LayoutKind.Sequential)]
    public struct Icon {public int IsIcon; public int X,Y; public IntPtr Mask,Color;}
    [StructLayout(LayoutKind.Sequential)]
    public struct Cursor {public int Size, Flags; public IntPtr Handle; public int X,Y;}

    [DllImport("user32")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls,string title);
    public static IntPtr SettingsWindow() {return FindWindowW("Zed::Window","宠物光标");}
    public static IntPtr Layer() {return FindWindowW("CatCursor.Overlay",null);}
    public static IntPtr Tray() {return FindWindowW("CatCursor.Tray",null);}
    [StructLayout(LayoutKind.Sequential)]
    public struct IconId {public int Size; public IntPtr Hwnd; public int Id; public Guid Guid;}
    [DllImport("shell32")] static extern int Shell_NotifyIconGetRect(ref IconId id,out Rect rect);
    public static bool HasIcon(IntPtr hwnd) {
        IconId icon = new IconId { Size=Marshal.SizeOf(typeof(IconId)), Hwnd=hwnd, Id=1 };
        Rect r;
        return Shell_NotifyIconGetRect(ref icon,out r)>=0 && r.R>r.L && r.B>r.T;
    }
    public delegate bool WindowCallback(IntPtr hwnd,IntPtr args);
    [DllImport("user32")] static extern bool EnumWindows(WindowCallback callback,IntPtr args);
    [DllImport("user32",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd,System.Text.StringBuilder buffer,int size);
    public static IntPtr Dialog(int pid) {return FindOwned(pid,"#32770");}
    public static IntPtr FindOwned(int pid, string cls) {
        var dlg=IntPtr.Zero;
        EnumWindows((h,arg)=>{
            uint owner;
            GetWindowThreadProcessId(h,out owner);
            if(owner==pid && IsWindowVisible(h)) {
                var name=new System.Text.StringBuilder(64);
                GetClassName(h,name,64);
                if(name.ToString()==cls) {dlg=h;return false;}
            }
            return true;
        },IntPtr.Zero);
        return dlg;
    }
    [DllImport("user32")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
    [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h,out Rect r);
    [DllImport("user32")] public static extern bool GetClientRect(IntPtr h,out Rect r);
    [DllImport("user32")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
    [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] public static extern bool PostThreadMessageW(uint thread,uint msg,IntPtr w,IntPtr l);
    [DllImport("user32")] public static extern bool PostMessageW(IntPtr h,uint msg,IntPtr w,IntPtr l);
    [DllImport("user32")] static extern IntPtr SendMessageW(IntPtr h,uint msg,IntPtr w,IntPtr l);
    public static IntPtr TrayImage() {return SendMessageW(Tray(),0x007f,IntPtr.Zero,IntPtr.Zero);}
    [DllImport("user32")] static extern uint GetMenuState(IntPtr menu,uint id,uint flags);
    [DllImport("user32", CharSet=CharSet.Unicode)] static extern int GetMenuStringW(IntPtr menu,uint id,System.Text.StringBuilder text,int max,uint flags);
    public static bool ThemeMenu(IntPtr popup, string selected) {
        // MN_GETHMENU on our own Win32 popup. All four choices must be
        // directly accessible, with just the active one checked.
        var menu=SendMessageW(popup,0x01e1,IntPtr.Zero,IntPtr.Zero);
        string[] names={"二宝","三宝","桃子","大黄"};
        for(int i=0;i<names.Length;i++){
            var text=new System.Text.StringBuilder(24);
            uint id=(uint)(10+i);
            if(GetMenuStringW(menu,id,text,24,0)==0 || text.ToString()!=names[i]) return false;
            uint flags=GetMenuState(menu,id,0);
            if((flags&3)!=0 || ((flags&8)!=0)!=(names[i]==selected)) return false;
        }
        return true;
    }
    [DllImport("user32")] public static extern bool ShowWindowAsync(IntPtr h,int how);
    [DllImport("user32")] public static extern bool GetCursorInfo(ref Cursor c);
    [DllImport("user32")] public static extern bool GetIconInfo(IntPtr h,out Icon i);
    [DllImport("user32")] public static extern IntPtr LoadCursorW(IntPtr h,IntPtr id);
    [DllImport("gdi32")] public static extern bool DeleteObject(IntPtr obj);
    public static string Slots(){
        string result="";
        foreach(int slot in new[]{32512,32649,32514,32650,32513,32645,32644,32642,32643,32515,32646}) {
            var h=LoadCursorW(IntPtr.Zero,new IntPtr(slot));
            Icon i;
            if(!GetIconInfo(h,out i)) throw new Exception("GetIconInfo");
            result+=slot+"="+i.X+","+i.Y+" ";
            if(i.Mask!=IntPtr.Zero) DeleteObject(i.Mask);
            if(i.Color!=IntPtr.Zero) DeleteObject(i.Color);
        }
        return result;
    }
    [DllImport("user32", CharSet=CharSet.Unicode)] static extern IntPtr CreateWindowExW(int ex,string cls,string title,int style,int x,int y,int width,int height,IntPtr parent,IntPtr menu,IntPtr module,IntPtr data);
    [DllImport("user32")] static extern IntPtr DefWindowProcW(IntPtr window,uint message,IntPtr w,IntPtr l);
    [DllImport("user32")] static extern bool DestroyWindow(IntPtr window);
    [DllImport("user32")] static extern IntPtr SetCursor(IntPtr cursor);
    [DllImport("user32")] static extern IntPtr GetCursor();
    // Exercise the native sizing frame without moving the user's pointer or
    // sending input to other applications. Test both ends of all four axes.
    public static void CheckBorders() {
        var z=IntPtr.Zero;
        var old=GetCursor();
        var window=CreateWindowExW(0x08000080,"STATIC","CatCursor border check",0x00CF0000,
            100,100,500,400,z,z,z,z);
        if(window==z) throw new Exception("Could not create sizing frame");
        try {
            Rect rect;
            if(!GetWindowRect(window,out rect)) throw new Exception("Could not measure sizing frame");
            int l=rect.L+1, t=rect.T+1, r=rect.R-2, b=rect.B-2;
            int x=(l+r)/2, y=(t+b)/2;
            int[][] points={
                new[]{x,t,12,32645}, new[]{x,b,15,32645},
                new[]{l,y,10,32644}, new[]{r,y,11,32644},
                new[]{l,t,13,32642}, new[]{r,b,17,32642},
                new[]{r,t,14,32643}, new[]{l,b,16,32643}
            };
            foreach(var p in points) {
                var hit=DefWindowProcW(window,0x84,z,new IntPtr((p[1]<<16)|(p[0]&65535))).ToInt32();
                if(hit!=p[2]) throw new Exception("WM_NCHITTEST returned "+hit+" instead of "+p[2]);
                DefWindowProcW(window,0x20,window,new IntPtr(0x02000000|hit));
                var expected=LoadCursorW(z,new IntPtr(p[3]));
                if(expected==z || GetCursor()!=expected)
                    throw new Exception("Unexpected cursor at hit "+hit+" expected "+expected+" got "+GetCursor());
            }
        } finally {
            SetCursor(old);
            DestroyWindow(window);
        }
    }
    public static string Describe(IntPtr overlay) {
        var c = new Cursor(){Size=Marshal.SizeOf(typeof(Cursor))};
        GetCursorInfo(ref c);
        Rect r;
        GetWindowRect(overlay,out r);
        return "visible="+IsWindowVisible(overlay)+" at "+(r.L-c.X)+","+(r.T-c.Y)+" size "+(r.R-r.L)+"x"+(r.B-r.T)+" cursor="+c.Handle+" flags="+c.Flags;
    }
}
'@

function Save-CatWindow([IntPtr]$Window, [string]$File) {
    $rect = [CatTest+Rect]::new()
    if (![CatTest]::GetWindowRect($Window,[ref]$rect)) { throw "No window" }
    $bmp = [System.Drawing.Bitmap]::new($rect.R - $rect.L, $rect.B - $rect.T)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $dc = $g.GetHdc()
    try {
        if (![CatTest]::PrintWindow($Window,$dc,2)) { throw "PrintWindow failed" }
    } finally {
        $g.ReleaseHdc($dc)
        $g.Dispose()
    }
    $bmp.Save([System.IO.Path]::Combine($review,$File),[System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

function Send-CatToggle([uint32]$ThreadId) {
    if (![CatTest]::PostThreadMessageW($ThreadId,0x0312,1,0)) { throw 'WM_HOTKEY' }
    Start-Sleep -Milliseconds 950
}

function Wait-CatState([scriptblock]$Condition, [string]$Name) {
    for ($i=0; $i -lt 80; $i++) {
        if (& $Condition) {return}
        Start-Sleep -Milliseconds 80
    }
    throw "Timed out waiting for $Name"
}

function Test-CatOwner([IntPtr]$Window, [int]$ProcessId) {
    $owner = [uint32]0
    [void][CatTest]::GetWindowThreadProcessId($Window,[ref]$owner)
    return $owner -eq $ProcessId
}

function Test-CatIcon([string]$Theme) {
    # WM_GETICON exposes the exact HICON passed to Explorer. Check the
    # artwork, not just a change of handle or the menu's selected label.
    $handle=[CatTest]::TrayImage()
    if ($handle -eq [IntPtr]::Zero -or ![CatTest]::HasIcon($tray)) {throw 'No themed notification icon'}
    $icon=[System.Drawing.Icon]::FromHandle($handle)
    $bitmap=$icon.ToBitmap()
    try {
        $bitmap.Save("$review\icon-$Theme.png", [System.Drawing.Imaging.ImageFormat]::Png)
        $colors=@{Erbao=0x71788a; Sanbao=0xda914f; Taozi=0x302e39; Dahuang=0xe99536}
        $count=0
        for ($y=0; $y -lt $bitmap.Height; $y++) {
            for ($x=0; $x -lt $bitmap.Width; $x++) {
                if (($bitmap.GetPixel($x,$y).ToArgb() -band 0xffffff) -eq $colors[$Theme]) {$count++}
            }
        }
        if ($count -lt 3) {throw "Tray icon did not show $Theme"}
    } finally { $bitmap.Dispose(); $icon.Dispose() }
}

function Test-CatMenu([string]$Expected, [string]$Picture) {
    [void][CatTest]::PostMessageW($tray,0x8001,$anchor,0x1007b)
    try {
        Wait-CatState { [CatTest]::FindOwned($app.Id,'#32768') -ne [IntPtr]::Zero } 'tray context menu'
        Start-Sleep -Milliseconds 220
        $popup=[CatTest]::FindOwned($app.Id,'#32768')
        Save-CatWindow $popup $Picture
        if (![CatTest]::ThemeMenu($popup,$Expected)) { throw "Tray menu missing theme or check mark for $Expected" }
    } finally {
        [void][CatTest]::PostMessageW($tray,0x001f,0,0)
    }
    Wait-CatState { [CatTest]::FindOwned($app.Id,'#32768') -eq [IntPtr]::Zero } 'tray menu dismissal'
}

function Set-CatTestTheme([int]$Command, [string]$Expected) {
    [void][CatTest]::PostMessageW($tray,0x0111,$Command,0)
    Wait-CatState { (Get-Content -Raw -LiteralPath $prefs | ConvertFrom-Json).theme -eq $Expected } "save $Expected"
    Test-CatIcon $Expected
    if ([CatTest]::Slots() -ne $before) { throw 'Changing theme should not resume a paused cursor' }
}

function Invoke-CatControl([IntPtr]$Window, [int]$X, [int]$Y) {
    $rect=[CatTest+Rect]::new()
    if (![CatTest]::GetClientRect($Window,[ref]$rect)) {throw 'No client area'}
    $point=([int]($Y*$rect.B/548) -shl 16) -bor [int]($X*$rect.R/792)
    # Client messages are addressed to our test window only.
    [void][CatTest]::PostMessageW($Window,0x0200,0,$point)
    Start-Sleep -Milliseconds 60
    [void][CatTest]::PostMessageW($Window,0x0201,1,$point)
    Start-Sleep -Milliseconds 60
    [void][CatTest]::PostMessageW($Window,0x0202,0,$point)
    Start-Sleep -Milliseconds 200
}

if ([CatTest]::Layer() -ne [IntPtr]::Zero -or (Get-Process -Name catcursor -ErrorAction SilentlyContinue)) {
    throw 'Close CatCursor before running this check.'
}
$context = [CatTest]::SetThreadDpiAwarenessContext(-4)
$before = [CatTest]::Slots()
$launch = @{FilePath=$exe; ArgumentList='--preview'; PassThru=$true; WindowStyle='Hidden'; RedirectStandardError="$review\app.stderr.log"}
if ($TestTray) {
    # A throwaway LOCALAPPDATA tests persistence without using the real preferences.
    $profileRoot = Join-Path $review ("tray-" + [Guid]::NewGuid().ToString('N'))
    [void][System.IO.Directory]::CreateDirectory("$profileRoot\CatCursor")
    $prefs = "$profileRoot\CatCursor\settings.json"
    [IO.File]::WriteAllText($prefs,'{"enabled":false}')
    $launch.Environment=@{LOCALAPPDATA=$profileRoot}
    $launch.ArgumentList='--startup'
}
$app = Start-Process @launch
$main = [IntPtr]::Zero
$tray = [IntPtr]::Zero
try {
    Wait-CatState { Test-CatOwner ([CatTest]::Tray()) $app.Id } 'tray controller'
    $tray=[CatTest]::Tray()
    if ($TestTray) {
        Wait-CatState { [CatTest]::HasIcon($tray) } 'notification icon'
        Test-CatIcon 'Erbao'
        Start-Sleep -Milliseconds 600
        if ([CatTest]::SettingsWindow() -ne [IntPtr]::Zero -or [CatTest]::IsWindowVisible($tray)) {throw 'Login opened a window'}
        Write-Output 'Login started with a tray icon and no settings window'
        # Send the same notification as a left click on our icon.
        [void][CatTest]::PostMessageW($tray,0x8001,0,0x10400)
    }
    for ($i=0; $i -lt 100; $i++) {
        $app.Refresh()
        if ($app.HasExited) {throw "Exited early with code $($app.ExitCode)"}
        $candidate = [CatTest]::SettingsWindow()
        $pidFound = [uint32]0
        [void][CatTest]::GetWindowThreadProcessId($candidate,[ref]$pidFound)
        if ($pidFound -eq $app.Id) { $main=$candidate; break }
        Start-Sleep -Milliseconds 100
    }
    if ($main -eq [IntPtr]::Zero) {throw 'No GPUI window'}
    $overlay = [CatTest]::Layer()
    $owner = [uint32]0
    $thread = [CatTest]::GetWindowThreadProcessId($overlay,[ref]$owner)
    if ($owner -ne $app.Id) {throw 'Missing test overlay'}
    Start-Sleep -Milliseconds 350
    if ($TestTray) {
        Wait-CatState { [CatTest]::IsWindowVisible($main) } 'tray activation to show settings'
    } else {
        [void][CatTest]::ShowWindowAsync($main,4)
    }
    Start-Sleep -Milliseconds 900
    $app.Refresh()
    Save-CatWindow $main 'settings.png'
    Write-Output "GPUI $($app.MainWindowTitle) PID=$owner"
    if ([CatTest]::Slots() -ne $before) {throw "Preview switched cursors ${before}=> $([CatTest]::Slots())"}
    if ($ExerciseUI) {
        Invoke-CatControl $main 735 145
        Test-CatIcon 'Dahuang'
        Save-CatWindow $main 'dahuang.png'
        Invoke-CatControl $main 603 145
        Test-CatIcon 'Sanbao'
        Invoke-CatControl $main 365 437
        Save-CatWindow $main 'sanbao.png'
        Invoke-CatControl $main 426 437
        Save-CatWindow $main 'zoom-out.png'
        Invoke-CatControl $main 669 145
        Test-CatIcon 'Taozi'
        Invoke-CatControl $main 302 437
        Invoke-CatControl $main 160 354
        Save-CatWindow $main 'taozi.png'
        Invoke-CatControl $main 211 354
        Save-CatWindow $main 'joints.png'
        Invoke-CatControl $main 211 354
        Invoke-CatControl $main 365 473
        Invoke-CatControl $main 76 354
        Save-CatWindow $main 'forward.png'
        Invoke-CatControl $main 440 319
        Save-CatWindow $main 'reverse.png'
        Invoke-CatControl $main 440 353
        Invoke-CatControl $main 537 145
        Test-CatIcon 'Erbao'
        $names = @('vertical','horizontal','nwse','nesw')
        for ($i=0; $i -lt 4; $i++) {
            Invoke-CatControl $main (76 + $i * 109) 509
            Start-Sleep -Milliseconds 410
            Save-CatWindow $main ("resize-" + $names[$i] + ".png")
        }
        Invoke-CatControl $main 118 401
    }
    if ($TestTray) {
        $rect = [CatTest+Rect]::new()
        [void][CatTest]::GetWindowRect($main,[ref]$rect)
        $anchor = (($rect.T + 80) -shl 16) -bor (($rect.L + 50) -band 0xffff)
        Test-CatMenu '二宝' 'tray-erbao.png'
        Set-CatTestTheme 11 'Sanbao'
        Test-CatMenu '三宝' 'tray-menu.png'
        Save-CatWindow $main 'tray-sync.png'
        [void][CatTest]::PostMessageW($main,0x0010,0,0)
        Wait-CatState { [CatTest]::SettingsWindow() -eq [IntPtr]::Zero } 'silent first close to tray'
        if ([CatTest]::Dialog($app.Id) -ne [IntPtr]::Zero) { throw 'Unexpected close prompt' }
        if ($app.HasExited -or ![CatTest]::HasIcon($tray)) {throw 'Closing settings removed tray'}
        Set-CatTestTheme 10 'Erbao'
        Set-CatTestTheme 13 'Dahuang'
        Test-CatMenu '大黄' 'tray-dahuang.png'
        Set-CatTestTheme 12 'Taozi'
        Test-CatMenu '桃子' 'tray-taozi.png'
        if ([CatTest]::SettingsWindow() -ne [IntPtr]::Zero) {throw 'Theme selection opened settings'}
        $second=Start-Process -FilePath $exe -ArgumentList '--startup' -PassThru -WindowStyle Hidden
        if (!$second.WaitForExit(3000) -or [CatTest]::SettingsWindow() -ne [IntPtr]::Zero) {throw 'Duplicate login reopened settings'}
        $second=Start-Process -FilePath $exe -PassThru -WindowStyle Hidden
        if (!$second.WaitForExit(3000)) {throw 'Duplicate instance running'}
        Wait-CatState { Test-CatOwner ([CatTest]::SettingsWindow()) $app.Id } 'manual reactivation'
        $main=[CatTest]::SettingsWindow()
        Start-Sleep -Milliseconds 350
        [void][CatTest]::PostMessageW($main,0x0010,0,0)
        Wait-CatState { [CatTest]::SettingsWindow() -eq [IntPtr]::Zero } 'second silent close'
        if ([CatTest]::Dialog($app.Id) -ne [IntPtr]::Zero -or $app.HasExited) { throw 'Second close should be silent' }
        [void][CatTest]::PostMessageW($tray,0x0111,1,0)
        Wait-CatState { Test-CatOwner ([CatTest]::SettingsWindow()) $app.Id } 'open settings menu command'
        $main=[CatTest]::SettingsWindow()
        Start-Sleep -Milliseconds 500
        Write-Output 'Silent closing, four tray themes, menu checks, duplicate launch and reopen passed'
    }
    if ($TestPointer) {
        Write-Output "Initial $before"
        Send-CatToggle $thread
        $enabled = [CatTest]::Slots()
        Write-Output "Enabled $enabled"
        Save-CatWindow $main 'active.png'
        if ($enabled -eq $before) {throw 'Expected changed cursor slots'}
        foreach ($slot in @(32645,32644,32642,32643)) {
            $center=($enabled -split ' ')[0].Split('=')[1]
            if ($enabled -notlike "*$slot=$center *") {
                throw "Resize slot $slot is off center"
            }
        }
        foreach ($slot in @(32515,32646)) {
            if ([string]($enabled -split ' ' -like "$slot=*") -ne [string]($before -split ' ' -like "$slot=*")) {
                throw "Unrelated precision cursor $slot changed"
            }
        }
        [CatTest]::CheckBorders()
        Write-Output 'Windows picked the four expected sizing handles across eight edges and corners'
        [void][CatTest]::ShowWindowAsync($main,6)
        Start-Sleep -Milliseconds 500
        Write-Output ([CatTest]::Describe($overlay))
        if ([CatTest]::IsWindowVisible($overlay)) { Save-CatWindow $overlay 'overlay.png' }
        if ($TestTray) {
            [void][CatTest]::PostMessageW($tray,0x0111,2,0)
            Start-Sleep -Milliseconds 950
        } else {Send-CatToggle $thread}
        if ([CatTest]::Slots() -ne $before -or [CatTest]::IsWindowVisible($overlay)) {throw 'Pause failed'}
        Write-Output 'Paused and restored'
        Send-CatToggle $thread
        if ([CatTest]::Slots() -ne $enabled) {throw 'Resume failed'}
        Write-Output 'Resumed'
        if ($CheckWatchdog) {
            # Only the disposable --preview instance started here. Leave its
            # independent cursor watchdog in place to handle abrupt exit.
            $app.Kill()
            if (!$app.WaitForExit(3000)) { throw 'Test instance did not exit' }
            Write-Output 'Simulated unexpected process exit'
        }
    }
} finally {
    if (!$app.HasExited) {
        if (Test-CatOwner $tray $app.Id) { [void][CatTest]::PostMessageW($tray,0x0111,3,0) }
        elseif (Test-CatOwner $main $app.Id) { [void][CatTest]::PostMessageW($main,0x0010,0,0) }
        if (!$app.WaitForExit(4500)) { throw "CatCursor did not close, PID $($app.Id)" }
    }
    Start-Sleep -Milliseconds 600
    if ($tray -ne [IntPtr]::Zero -and [CatTest]::HasIcon($tray) -and !$CheckWatchdog) { throw 'Tray icon left behind' }
    $after = [CatTest]::Slots()
    [void][CatTest]::SetThreadDpiAwarenessContext($context)
    if ($after -ne $before) { throw "Original hotspots were not restored ${before}=> ${after}" }
    Write-Output "Closed and restored (exit $($app.ExitCode))"
    Get-Content -LiteralPath "$review\app.stderr.log" -Tail 16
}

if ($TestTray -and !$CheckWatchdog) {
    # Restart in the same isolated profile and verify the restored theme.
    $saved = Get-Content -Raw -LiteralPath $prefs | ConvertFrom-Json
    if ($saved.theme -ne 'Taozi') { throw 'Tray theme missing on exit' }
    $saved.enabled = $false
    [IO.File]::WriteAllText($prefs, ($saved | ConvertTo-Json -Compress))
    $tray = [IntPtr]::Zero
    $app = Start-Process @launch
    try {
        Wait-CatState { Test-CatOwner ([CatTest]::Tray()) $app.Id } 'restarted controller'
        $tray = [CatTest]::Tray()
        Wait-CatState { [CatTest]::HasIcon($tray) } 'restarted icon'
        Test-CatIcon 'Taozi'
        Test-CatMenu '桃子' 'tray-restored.png'
        [void][CatTest]::PostMessageW($tray,0x8001,0,0x10400)
        Wait-CatState {
            $hwnd = [CatTest]::SettingsWindow()
            (Test-CatOwner $hwnd $app.Id) -and [CatTest]::IsWindowVisible($hwnd)
        } 'settings after restart'
        Start-Sleep -Milliseconds 350
        $main = [CatTest]::SettingsWindow()
        if (!(Test-CatOwner $main $app.Id)) { throw 'Missing restarted settings window' }
        [void][CatTest]::PostMessageW($main,0x0010,0,0)
        Wait-CatState { [CatTest]::SettingsWindow() -eq [IntPtr]::Zero } 'silent close after restart'
        if ($app.HasExited -or [CatTest]::Dialog($app.Id) -ne [IntPtr]::Zero -or ![CatTest]::HasIcon($tray)) {
            throw 'Unexpected close behavior after restart'
        }
        Write-Output 'Restored the tray selection and closed silently after restart'
    } finally {
        if (Test-CatOwner $tray $app.Id) { [void][CatTest]::PostMessageW($tray,0x0111,3,0) }
        if (!$app.WaitForExit(4500)) { throw "Restarted CatCursor did not exit, PID $($app.Id)" }
    }
}
