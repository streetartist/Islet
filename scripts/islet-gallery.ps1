# Uses a fresh gallery example and targets that process only.
[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$Exe,[string]$Trace)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
function Wait-IsletControl([string]$name,[string]$kind){
    for($step=0;$step -lt 65;$step++){
        $proc.Refresh()
        if($proc.HasExited){throw "Gallery exited with $($proc.ExitCode)"}
        if($proc.MainWindowHandle -ne [IntPtr]::Zero){
            $root=[System.Windows.Automation.AutomationElement]::FromHandle($proc.MainWindowHandle)
            if($null -ne $root -and $root.Current.ProcessId -eq $proc.Id){
                $items=$root.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
                foreach($item in $items){
                    if($item.Current.Name -eq $name -and (!$kind -or $item.Current.ControlType.ProgrammaticName -eq $kind)){return $item}
                }
            }
        }
        Start-Sleep -Milliseconds 60
    }
    throw "Missing control $name. Received $($items|ForEach-Object {$_.Current.Name})"
}
if(!('IsletGalleryProbe' -as [type])){
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class IsletGalleryProbe{
  [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr a);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h,uint msg,IntPtr w,IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [StructLayout(LayoutKind.Sequential)] struct Point{public int X,Y;}
  [DllImport("user32.dll")] static extern bool ScreenToClient(IntPtr h,ref Point p);
  [StructLayout(LayoutKind.Sequential)] struct Box{public int left,top,right,bottom;}
  [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h,out Box rect);
  public static int Width(IntPtr h){Box b;if(!GetClientRect(h,out b))throw new Exception("window unavailable");return b.right;}
  public static void Resize(IntPtr h,int width){
    Box b;
    if(!GetClientRect(h,out b))throw new Exception("window unavailable");
    int y=(b.bottom/2)<<16;
    IntPtr at=(IntPtr)(y|(b.right-3)), end=(IntPtr)(y|(width-3));
    PostMessageW(h,513,(IntPtr)1,at);
    PostMessageW(h,512,(IntPtr)1,end);
    PostMessageW(h,514,IntPtr.Zero,end);
  }
  public static void Click(IntPtr h,int x,int y){
    var p=new Point{X=x,Y=y};ScreenToClient(h,ref p);
    var xy=(IntPtr)((p.Y<<16)|(p.X&65535));
    PostMessageW(h,513,(IntPtr)1,xy);PostMessageW(h,514,IntPtr.Zero,xy);
  }
}
'@
}
function Invoke-IsletControl([string]$name){
    $element=Wait-IsletControl $name
    if($element.Current.ProcessId -ne $proc.Id){throw 'Wrong automation target'}
    $box=$element.Current.BoundingRectangle
    if($box.IsEmpty){throw "Empty hit region $name"}
    [IsletGalleryProbe]::Click($proc.MainWindowHandle,$box.X+$box.Width/2,$box.Y+$box.Height/2)
    Start-Sleep -Milliseconds 155
}
function Set-IsletGalleryWidth([int]$width){
    $proc.Refresh()
    $handle=$proc.MainWindowHandle
    if($handle -eq [IntPtr]::Zero){throw "No gallery window"}
    [IsletGalleryProbe]::Resize($handle,$width)
    for($step=0;$step -lt 60;$step++){
        Start-Sleep -Milliseconds 50
        $actual=[IsletGalleryProbe]::Width($handle)
        if([math]::Abs($actual-$width) -le 2){Start-Sleep -Milliseconds 110;return}
    }
    throw "Resize expected $width pixels, got $actual"
}
function Send-IsletGalleryKey([int]$key){
    $null=[IsletGalleryProbe]::PostMessageW($proc.MainWindowHandle,256,[IntPtr]$key,[IntPtr]0)
    Start-Sleep -Milliseconds 150
}
$old=[IsletGalleryProbe]::SetThreadDpiAwarenessContext([IntPtr](-4))
$params=@{FilePath=$Exe;WindowStyle='Hidden';PassThru=$true}
if($Trace){$params.ArgumentList=@('--trace',('"' + [IO.Path]::GetFullPath($Trace) + '"'))}
$proc=Start-Process @params
try{
    if($Trace){
        $null=Wait-IsletControl '暂停动画'
        Start-Sleep -Milliseconds 1950
    }
    Invoke-IsletControl '暂停动画'
    $null=Wait-IsletControl '播放动画'
    Start-Sleep -Milliseconds 720
    $proc.Refresh();$start=$proc.TotalProcessorTime
    Start-Sleep -Milliseconds 900
    $proc.Refresh()
    "PASS pause and resume label. Idle CPU in 900 ms = $(($proc.TotalProcessorTime-$start).TotalMilliseconds) ms"
    Invoke-IsletControl '山峦轮廓，远山叠影'
    $null=Wait-IsletControl '孤岛微光'
    Send-IsletGalleryKey 40
    Send-IsletGalleryKey 13
    $null=Wait-IsletControl '山峦轮廓，孤岛微光'
    'PASS menu arrow and enter'
    Invoke-IsletControl '恢复默认'
    $null=Wait-IsletControl '取消'
    Send-IsletGalleryKey 27
    $null=Wait-IsletControl '深色界面'
    'PASS dialog escape and background restore'
    Invoke-IsletControl '动效'
    $slider=Wait-IsletControl '流动速度' 'ControlType.Slider'
    if($slider.Current.ControlType -ne [System.Windows.Automation.ControlType]::Slider){throw 'Missing slider'}
    $range=$slider.GetCurrentPattern([System.Windows.Automation.RangeValuePattern]::Pattern)
    $range.SetValue(2.6)
    Start-Sleep -Milliseconds 300
    $updated=(Wait-IsletControl '流动速度' 'ControlType.Slider').GetCurrentPattern([System.Windows.Automation.RangeValuePattern]::Pattern).Current.Value
    if([math]::Abs($updated-2.6) -gt 0.01){throw "Range update failed $updated"}
    'PASS range value via UI Automation'
    $oldPixels=[IsletGalleryProbe]::Width($proc.MainWindowHandle)
    $narrowPixels=[int](460*[IsletGalleryProbe]::GetDpiForWindow($proc.MainWindowHandle)/96)
    if($oldPixels -gt $narrowPixels){
        Set-IsletGalleryWidth $narrowPixels
        $null=Wait-IsletControl '流动速度' 'ControlType.Slider'
        Set-IsletGalleryWidth $oldPixels
        $restored=(Wait-IsletControl '流动速度' 'ControlType.Slider').GetCurrentPattern([System.Windows.Automation.RangeValuePattern]::Pattern).Current.Value
        if([math]::Abs($restored-2.6) -gt 0.01){throw "Resize lost slider value"}
        "PASS native responsive resize $oldPixels -> $narrowPixels -> $oldPixels and preserved form state"
    }
    Invoke-IsletControl '色板'
    Invoke-IsletControl '跳至末项'
    Invoke-IsletControl '色板 100000'
    Invoke-IsletControl '跳至首项'
    $null=Wait-IsletControl '色板 000001'
    'PASS seek to 100000 and back to 1'
    Invoke-IsletControl '外观'
    Invoke-IsletControl '恢复默认'
    $null=Wait-IsletControl '取消'
    Invoke-IsletControl '恢复默认'
    $null=Wait-IsletControl '暂停动画'
    'PASS accept dialog'
    Invoke-IsletControl '隐藏设置'
    Invoke-IsletControl '打开设置'
    $null=Wait-IsletControl '深色界面'
    Invoke-IsletControl '关闭'
    if(!$proc.WaitForExit(4500) -or $proc.ExitCode){throw 'Gallery did not exit'}
    'PASS native close'
}finally{
    if(!$proc.HasExited){$null=$proc.CloseMainWindow();$null=$proc.WaitForExit(3500)}
    [void][IsletGalleryProbe]::SetThreadDpiAwarenessContext($old)
}
