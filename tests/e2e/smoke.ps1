# End to end: opens a portable copy, visits every page and measures the program's own cost.
# It only navigates: no switch, delete or repair button is pressed. Needs an unlocked desktop.
param([Parameter(Mandatory)][string]$Exe, [string]$Expect)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
if (Get-Process nitido -ErrorAction SilentlyContinue) { throw 'Close Nitido first: only one copy can run.' }

$work = Join-Path ([IO.Path]::GetTempPath()) "nitido-e2e-$PID"
New-Item -ItemType Directory -Force (Join-Path $work 'data') | Out-Null
Copy-Item $Exe (Join-Path $work 'nitido.exe')
Set-Content (Join-Path $work 'portable.txt') 'test' -Encoding ascii
Set-Content (Join-Path $work 'data\settings.json') '{"language":"es","theme":"dark","refreshSeconds":2}' -Encoding ascii

$pages = 'Inicio', 'Análisis inteligente', 'Rendimiento', 'Procesos', 'Limpieza', 'Almacenamiento', 'Arranque', 'Aplicaciones', 'Privacidad',
    'Servicios', 'Perfiles', 'Mantenimiento', 'Personalización', 'Lanzador', 'Teclado', 'Qué ha cambiado', 'Historial y restauración', 'Configuración'
$failures = @()
$clock = [Diagnostics.Stopwatch]::StartNew()
$app = Start-Process (Join-Path $work 'nitido.exe') -PassThru
try {
    # Found by its class: the process also owns an invisible helper window that
    # MainWindowHandle sometimes returns instead.
    $mine = New-Object System.Windows.Automation.AndCondition(
        (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ProcessIdProperty, $app.Id)),
        (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'Tauri Window')))
    $root = $null
    while (-not $root -and $clock.Elapsed.TotalSeconds -lt 30) {
        Start-Sleep -Milliseconds 100
        $root = [System.Windows.Automation.AutomationElement]::RootElement.FindFirst([System.Windows.Automation.TreeScope]::Children, $mine)
    }
    if (-not $root) { throw 'no window' }
    function Find($name, [switch]$Heading) {
        $condition = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $name)
        $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition) | Where-Object {
            if ($Heading) { $_.Current.LocalizedControlType -match 'heading|encabezado|título' }
            else { $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button }
        } | Select-Object -First 1
    }
    function Wait-Until($name, [switch]$Heading) {
        for ($i = 0; $i -lt 100; $i++) {
            $found = Find $name -Heading:$Heading
            if ($found) { return $found }
            Start-Sleep -Milliseconds 100
        }
    }
    if (-not (Wait-Until 'Configuración')) {
        $seen = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
        "window '$($root.Current.Name)' ($($root.Current.ClassName)), $($seen.Count) elements after $([int]$clock.Elapsed.TotalSeconds) s:"
        $seen | ForEach-Object { $_.Current.Name } | Where-Object { $_ } | Select-Object -First 15
        throw 'the interface did not load'
    }
    "interface ready: {0:N1} s" -f $clock.Elapsed.TotalSeconds
    # For example the Windows version that the start page must show.
    if ($Expect) {
        $seen = $null
        for ($i = 0; $i -lt 100 -and -not $seen; $i++) {
            $seen = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) |
                Where-Object { $_.Current.Name -like "*$Expect*" } | Select-Object -First 1
            if (-not $seen) { Start-Sleep -Milliseconds 100 }
        }
        if (-not $seen) { $failures += "the start page does not mention $Expect" }
    }

    foreach ($page in $pages) {
        $button = Wait-Until $page
        if (-not $button) { $failures += "$page (no button)"; continue }
        $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
        Start-Sleep 1
        # The start page is headed by the computer's name, not by its own.
        if ($page -ne 'Inicio' -and -not (Wait-Until $page -Heading)) { $failures += "$page (no heading)" }
        elseif ($app.HasExited) { throw "closed on $page" }
        # A page can show its heading and still have had a command refused or fail.
        $errors = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) |
            Where-Object { $_.Current.Name -like 'No se pudo completar*' } | Select-Object -First 1
        if ($errors) { $failures += "$page ($($errors.Current.Name))" }
    }

    # Cost while idle on a page that does not poll.
    Start-Sleep 15
    $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId
    $ids = @($app.Id)
    for ($i = 0; $i -lt $ids.Count; $i++) { $ids += @($all | Where-Object ParentProcessId -eq $ids[$i] | ForEach-Object ProcessId) }
    function Cpu { (Get-Process -Id $ids -ErrorAction SilentlyContinue | ForEach-Object { $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum }
    $before = Cpu
    Start-Sleep 20
    "idle CPU: {0:N2} % of the computer" -f (((Cpu) - $before) / 20 / [Environment]::ProcessorCount * 100)
    $private = (Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } |
        Measure-Object WorkingSetPrivate -Sum).Sum
    "private memory: {0:N0} MB in {1} processes" -f ($private / 1MB), $ids.Count
}
finally {
    if (-not $app.HasExited) { Stop-Process -Id $app.Id -Confirm:$false }
    Start-Sleep 3
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
if ($failures) { "FAILED: $($failures -join ', ')"; exit 1 }
"all $($pages.Count) pages opened"
