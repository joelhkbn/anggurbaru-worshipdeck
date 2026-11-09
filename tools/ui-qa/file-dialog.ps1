param(
    [Parameter(Mandatory = $true)][string]$Title,
    [string]$Path = "",
    [switch]$Cancel,
    [string]$ProcessName = "worship-deck-native"
)

# Drives the rfd file dialog through UI Automation. rfd uses the modern
# IFileOpenDialog on Windows, which ignores the legacy CDM_* messages, so the
# dialog is filled and confirmed like a real user would.

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

$AE = [System.Windows.Automation.AutomationElement]
$root = $AE::RootElement
$titleCondition = New-Object System.Windows.Automation.PropertyCondition($AE::NameProperty, $Title)
$dialog = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $titleCondition)
if (-not $dialog) {
    Write-Output "dialog-not-found title=$Title"
    exit 1
}

function Find-ById($container, [string]$id) {
    $condition = New-Object System.Windows.Automation.PropertyCondition($AE::AutomationIdProperty, $id)
    return $container.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
}

if ($Cancel) {
    $cancelButton = Find-ById $dialog "2"
    if (-not $cancelButton) {
        $cancelCondition = New-Object System.Windows.Automation.PropertyCondition($AE::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
        $buttons = $dialog.FindAll([System.Windows.Automation.TreeScope]::Descendants, $cancelCondition)
        foreach ($button in $buttons) {
            if ($button.Current.Name -match "^(Cancel|Batal)$") { $cancelButton = $button; break }
        }
    }
    if ($cancelButton) {
        $invoke = $cancelButton.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
        $invoke.Invoke()
    }
    Start-Sleep -Milliseconds 500
    Write-Output ("dialog cancelled hwnd={0}" -f $dialog.Current.NativeWindowHandle)
    exit 0
}

# The file name edit is "1001" in the modern dialog and 0x480 based in classic.
$edit = Find-ById $dialog "1001"
if (-not $edit) {
    $editCondition = New-Object System.Windows.Automation.PropertyCondition($AE::ControlTypeProperty, [System.Windows.Automation.ControlType]::Edit)
    $edits = $dialog.FindAll([System.Windows.Automation.TreeScope]::Descendants, $editCondition)
    foreach ($candidate in $edits) {
        if ($candidate.Current.AutomationId -eq "1001" -or $candidate.Current.Name -match "File name|Nama file") {
            $edit = $candidate
            break
        }
    }
    if (-not $edit -and $edits.Count -gt 0) { $edit = $edits[$edits.Count - 1] }
}
if (-not $edit) {
    Write-Output "file-name-field-not-found"
    exit 1
}

$value = $edit.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
$value.SetValue($Path)
Start-Sleep -Milliseconds 300

$openButton = Find-ById $dialog "1"
if (-not $openButton) {
    $buttonCondition = New-Object System.Windows.Automation.PropertyCondition($AE::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
    $buttons = $dialog.FindAll([System.Windows.Automation.TreeScope]::Descendants, $buttonCondition)
    foreach ($button in $buttons) {
        if ($button.Current.Name -match "^(Open|Buka)$") { $openButton = $button; break }
    }
}
if (-not $openButton) {
    Write-Output "open-button-not-found"
    exit 1
}
$invoke = $openButton.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
$invoke.Invoke()
Start-Sleep -Milliseconds 700
Write-Output ("dialog ok path={0}" -f $Path)
