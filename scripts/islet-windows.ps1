# Start a fresh Desk process and address only its HWNDs.
[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$Exe)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
if(!('IsletDeskProbe' -as [type])){
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class IsletDeskProbe {
    delegate bool Callback(IntPtr h, IntPtr arg);
    [DllImport("user32.dll")] static extern bool EnumWindows(Callback callback,IntPtr arg);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint id);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h,StringBuilder title,int n);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,StringBuilder name,int n);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h,uint msg,IntPtr w,IntPtr l);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    [StructLayout(LayoutKind.Sequential)]
    public struct Box { public int Left,Top,Right,Bottom; }
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Box bounds);
    public static Box Bounds(IntPtr h) {
        Box b;
        if(!GetWindowRect(h,out b))throw new Exception("GetWindowRect failed");
        return b;
    }
    public static Dictionary<string,IntPtr> Windows(uint process) {
        var windows=new Dictionary<string,IntPtr>();
        EnumWindows(delegate(IntPtr h, IntPtr arg) {
            uint id;
            GetWindowThreadProcessId(h,out id);
            if(id!=process || !IsWindowVisible(h))return true;
            var text=new StringBuilder(256);
            GetClassName(h,text,text.Capacity);
            if(text.ToString()!="IsletWindow")return true;
            GetWindowText(h,text,text.Capacity);
            windows.Add(text.ToString(),h);
            return true;
        },IntPtr.Zero);
        return windows;
    }
}
'@
}
function Find-DeskWindows{
    $proc.Refresh()
    if($proc.HasExited){throw "Desk exited with $($proc.ExitCode)"}
    return [IsletDeskProbe]::Windows($proc.Id)
}
function Wait-DeskWindow([string]$title,[switch]$Remove){
    for($step=0;$step -lt 85;$step++){
        $wins=Find-DeskWindows
        if($wins.ContainsKey($title)){
            if(!$Remove){return $wins[$title]}
        }elseif($Remove){return}
        Start-Sleep -Milliseconds 55
    }
    throw "Unexpected window state for '$title'. Open windows $($wins.Keys)"
}
function Wait-DeskControl([string]$title,[string]$name,[string]$kind){
    $h=Wait-DeskWindow $title
    for($step=0;$step -lt 75;$step++){
        $root=[System.Windows.Automation.AutomationElement]::FromHandle($h)
        if($null -ne $root -and $root.Current.ProcessId -eq $proc.Id){
            $items=$root.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
            foreach($item in $items){
                if($item.Current.Name -eq $name -and (!$kind -or $item.Current.ControlType.ProgrammaticName -eq $kind)){return $item}
            }
        }
        Start-Sleep -Milliseconds 55
    }
    throw "Missing '$name' in '$title'. Received $($items|ForEach-Object {$_.Current.Name})"
}
function Invoke-DeskControl([string]$title,[string]$name){
    $el=Wait-DeskControl $title $name 'ControlType.Button'
    if($el.Current.ProcessId -ne $proc.Id){throw 'Wrong automation target'}
    $el.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Milliseconds 95
}
function Close-DeskWindow([string]$title){
    $h=Wait-DeskWindow $title
    if(![IsletDeskProbe]::PostMessageW($h,16,[IntPtr]0,[IntPtr]0)){throw 'WM_CLOSE failed'}
    Wait-DeskWindow $title -Remove
}
function Get-DeskRange{
    $el=Wait-DeskControl $settings '标题大小' 'ControlType.Slider'
    return $el.GetCurrentPattern([System.Windows.Automation.RangeValuePattern]::Pattern)
}
$homeTitle='Islet Desk'
$settings='Islet · 字形设置'
$first='Islet · 校样 01'
$second='Islet · 校样 02'
$third='Islet · 校样 03'
$old=[IsletDeskProbe]::SetThreadDpiAwarenessContext([IntPtr](-4))
$proc=Start-Process -FilePath $Exe -PassThru -WindowStyle Hidden
try{
    Invoke-DeskControl $homeTitle '新建校样'
    $null=Wait-DeskWindow $first
    Invoke-DeskControl $homeTitle '新建校样'
    $id2=Wait-DeskWindow $second
    Invoke-DeskControl $first '字形设置'
    $inspector=Wait-DeskWindow $settings
    Invoke-DeskControl $second '字形设置'
    $wins=Find-DeskWindows
    if($wins.Count -ne 4 -or $wins[$settings] -ne $inspector){throw 'Inspector was not reused'}
    'PASS four native windows including one shared inspector'
    $before=[IsletDeskProbe]::Bounds($id2)
    Invoke-DeskControl $second '最大化'
    $null=Wait-DeskControl $second '还原'
    $after=[IsletDeskProbe]::Bounds($id2)
    if(($after.Right-$after.Left) -lt ($before.Right-$before.Left) -or ($after.Bottom-$after.Top) -lt ($before.Bottom-$before.Top)){
        throw 'Maximize shrank the window'
    }
    Invoke-DeskControl $second '还原'
    $null=Wait-DeskControl $second '最大化'
    $restored=[IsletDeskProbe]::Bounds($id2)
    if(!$before.Equals($restored)){throw 'Restore lost the original screen rectangle'}
    "PASS maximize $($before.Right-$before.Left) x $($before.Bottom-$before.Top) to $($after.Right-$after.Left) x $($after.Bottom-$after.Top) and restore original position"
    (Get-DeskRange).SetValue(61)
    Start-Sleep -Milliseconds 220
    if((Get-DeskRange).Current.Value -ne 61){throw 'Range update failed'}
    Invoke-DeskControl $settings '切换直角'
    foreach($title in @($homeTitle,$first,$second,$settings)){
        $null=Wait-DeskControl $title '切换圆角'
    }
    'PASS theme update across every window and accessible range input'
    Close-DeskWindow $first
    Invoke-DeskControl $homeTitle '新建校样'
    $null=Wait-DeskWindow $third
    if((Wait-DeskWindow $second) -ne $id2){throw 'Sibling was recreated'}
    Invoke-DeskControl $third '切换圆角'
    $null=Wait-DeskControl $second '切换直角'
    'PASS close middle window, open next, preserve siblings'
    Close-DeskWindow $settings
    Invoke-DeskControl $second '字形设置'
    if((Get-DeskRange).Current.Value -ne 61){throw 'Shared setting reset'}
    'PASS reopen inspector and retain value'
    Close-DeskWindow $homeTitle
    Invoke-DeskControl $third '切换直角'
    $null=Wait-DeskControl $second '切换圆角'
    Close-DeskWindow $second
    Close-DeskWindow $third
    Invoke-DeskControl $settings '关闭'
    if(!$proc.WaitForExit(4500) -or $proc.ExitCode){throw 'Desk failed to exit after last window closed'}
    'PASS close main first, continue using remaining windows and exit on last close'
}finally{
    if(!$proc.HasExited){
        foreach($handle in [IsletDeskProbe]::Windows($proc.Id).Values){
            $null=[IsletDeskProbe]::PostMessageW($handle,16,[IntPtr]0,[IntPtr]0)
        }
        $null=$proc.WaitForExit(3000)
    }
    [void][IsletDeskProbe]::SetThreadDpiAwarenessContext($old)
}
