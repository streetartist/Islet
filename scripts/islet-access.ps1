# Uses a fresh counter example and targets that process only.
[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$Exe)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
function Wait-IsletControl([string]$name){
    for($step=0;$step -lt 55;$step++){
        $proc.Refresh()
        if($proc.HasExited){throw "Counter exited with $($proc.ExitCode)"}
        if($proc.MainWindowHandle -ne [IntPtr]::Zero){
            $root=[System.Windows.Automation.AutomationElement]::FromHandle($proc.MainWindowHandle)
            if($null -ne $root -and $root.Current.ProcessId -eq $proc.Id){
                $items=$root.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
                foreach($item in $items){
                    if($item.Current.Name -eq $name){return $item}
                }
            }
        }
        Start-Sleep -Milliseconds 60
    }
    throw "Missing control $name. Received $($items|ForEach-Object {$_.Current.Name})"
}
$proc=Start-Process -FilePath $Exe -WindowStyle Hidden -PassThru
try{
    $action=Wait-IsletControl '计数  ·  0'
    $box=Wait-IsletControl '输入名称'
    if($box.Current.ControlType -ne [System.Windows.Automation.ControlType]::Edit){throw 'Missing edit control'}
    "PASS Edit and button roles"
    foreach($count in 1,2,3){
        if($action.Current.ProcessId -ne $proc.Id){throw 'Unexpected process'}
        $pattern=$action.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
        $pattern.Invoke()
        $action=Wait-IsletControl "计数  ·  $count"
        "PASS Invoke $count"
    }
    $button=Wait-IsletControl '关闭'
    $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    if(!$proc.WaitForExit(3500) -or $proc.ExitCode){throw 'Counter did not exit'}
    'PASS Close'
}finally{
    if(!$proc.HasExited){$null=$proc.CloseMainWindow();$null=$proc.WaitForExit(3500)}
}
