# Drive just the fresh Desk process, with no global mouse input.
[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$Exe,[switch]$MeasureOnly)
$ErrorActionPreference='Stop'
if(!('IsletResizeProbe' -as [type])){
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class IsletResizeProbe {
    [StructLayout(LayoutKind.Sequential)]
    public struct Box{
        public int Left,Top,Right,Bottom;
        public int Width{get{return Right-Left;}}
        public int Height{get{return Bottom-Top;}}
    }
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out Box r);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint process);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h,uint message,IntPtr w,IntPtr l);
    public static Box Bounds(IntPtr h,uint process){
        uint id;Box r;
        GetWindowThreadProcessId(h,out id);
        if(process!=id || !GetWindowRect(h,out r))throw new Exception("Desk window was lost");
        return r;
    }
    public static void Pointer(IntPtr h,uint process,uint msg,int screenX,int screenY){
        var r=Bounds(h,process);
        var p=(IntPtr)(((screenY-r.Top)<<16)|((screenX-r.Left)&65535));
        if(!PostMessageW(h,msg,(IntPtr)(msg==514?0:1),p))throw new Exception("Cannot post to Desk");
    }
}
'@
}
$old=[IsletResizeProbe]::SetThreadDpiAwarenessContext([IntPtr](-4))
# 此探针只发送客户区鼠标消息，原生非客户区缩放由 window_modes 集成测试验证。
$proc=Start-Process -FilePath $Exe -ArgumentList '--custom' -WindowStyle Hidden -PassThru
try{
    for($i=0;$i -lt 130;$i++){
        $proc.Refresh()
        if($proc.HasExited){throw 'Desk ended early'}
        $handle=$proc.MainWindowHandle
        if($handle -ne [IntPtr]::Zero -and $proc.MainWindowTitle -eq 'Islet Desk'){break}
        Start-Sleep -Milliseconds 50
    }
    Start-Sleep -Milliseconds 240
    $scale=[IsletResizeProbe]::GetDpiForWindow($handle)/96.0
    $origin=[IsletResizeProbe]::Bounds($handle,$proc.Id)
    $minW=[int][Math]::Round(414*$scale)
    $minH=[int][Math]::Round(435*$scale)
    if($origin.Width -le $minW -or $origin.Height -le $minH){throw 'Insufficient work area for resize test'}
    $worst=0
    foreach($left in @($false,$true)){
        $startX=if($left){$origin.Left+12}else{$origin.Right-12}
        $startY=$origin.Bottom-12
        $dir=if($left){1}else{-1}
        [IsletResizeProbe]::Pointer($handle,$proc.Id,513,$startX,$startY)
        Start-Sleep -Milliseconds 100
        foreach($at in @(1.0,0.86,0.68,0.48,0.24,0.0)){
            $dx=[int][Math]::Round($dir*($origin.Width-$minW+128*$scale)*$at)
            $dy=-[int][Math]::Round(($origin.Height-$minH+116*$scale)*$at)
            $wantW=[Math]::Max($minW,$origin.Width-$dir*$dx)
            $wantH=[Math]::Max($minH,$origin.Height+$dy)
            $wantX=if($left){$origin.Right-$wantW}else{$origin.Left}
            [IsletResizeProbe]::Pointer($handle,$proc.Id,512,($startX+$dx),($startY+$dy))
            Start-Sleep -Milliseconds 145
            $current=[IsletResizeProbe]::Bounds($handle,$proc.Id)
            $err=[Math]::Max([Math]::Abs($current.Width-$wantW),[Math]::Abs($current.Height-$wantH))
            $err=[Math]::Max($err,[Math]::Abs($current.Left-$wantX))
            $worst=[Math]::Max($worst,$err)
            "left=$left at=$at wanted=$($wantW)x$wantH actual=$($current.Width)x$($current.Height) error=$err"
        }
        [IsletResizeProbe]::Pointer($handle,$proc.Id,514,$startX,$startY)
        Start-Sleep -Milliseconds 120
        if($worst -gt 2){break}
    }
    "Worst resize error $worst physical pixels at $($scale*100)%"
    if(!$MeasureOnly -and $worst -gt 2){throw 'Lost cursor-to-corner alignment'}
}finally{
    if(!$proc.HasExited){$null=$proc.CloseMainWindow();$null=$proc.WaitForExit(3500)}
    [void][IsletResizeProbe]::SetThreadDpiAwarenessContext($old)
}
