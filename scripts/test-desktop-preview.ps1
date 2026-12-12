[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Executable
)

$ErrorActionPreference = 'Stop'
$binary = (Resolve-Path -LiteralPath $Executable).Path
$session = 'opencodex-preview-' + [Guid]::NewGuid().ToString('N')

function Invoke-Desktop {
    $response = & agent-desktop @args --session $session | ConvertFrom-Json
    if (!$response.ok) {
        throw "$($response.command) failed ($($response.error.code)): $($response.error.message)"
    }
    $response.data
}

function Get-Nodes($node) {
    if ($null -eq $node) { return }
    $node
    foreach ($child in $node.children) { Get-Nodes $child }
}

function Get-WindowTree {
    $snapshot = Invoke-Desktop snapshot --window-id $windowId --max-depth 20
    if (!$snapshot.complete) { throw 'Agent Desktop returned an incomplete preview tree.' }
    @(Get-Nodes $snapshot.tree)
}

function Wait-WindowTree([string]$label) {
    $deadline = [DateTime]::UtcNow.AddSeconds(5)
    do {
        $nodes = Get-WindowTree
        if ($nodes.name -ccontains $label) { return $nodes }
    } while ([DateTime]::UtcNow -lt $deadline)
    throw "The preview did not expose '$label'."
}

function Find-Control($nodes, [string]$label, [string]$action) {
    $matches = @($nodes | Where-Object {
        $_.name -ceq $label -and $_.ref_id -and $action -in $_.available_actions
    })
    if ($matches.Count -ne 1) { throw "Expected one '$label' control with $action, found $($matches.Count)." }
    $matches[0].ref_id
}

function Assert-Value([string]$expected) {
    $editor = Find-Control (Get-WindowTree) 'Message' 'SetValue'
    $actual = Invoke-Desktop get $editor --property value
    if ($actual.value -cne $expected) { throw 'The composer value did not match the expected text.' }
}

$status = Invoke-Desktop status
if ($status.platform -ne 'windows' -or $status.permissions.accessibility.state -ne 'granted') {
    throw 'Agent Desktop needs Windows UI Automation in the interactive desktop session.'
}

$fixture = 'OpenCodex semantic preview test'
$launch = Invoke-Desktop launch $binary --arg=--chat-preview --no-attach
$windowId = $launch.window.id
if (!$windowId) { throw 'Agent Desktop did not return the preview window ID.' }

try {
    $null = Invoke-Desktop snapshot --window-id $windowId --wait-for 'textfield:Message' --wait-timeout 7000
    $tree = Wait-WindowTree 'Hide sidebar'
    $null = Invoke-Desktop toggle (Find-Control $tree 'Hide sidebar' 'Toggle')
    $tree = Wait-WindowTree 'Show sidebar'
    if ($tree.name -ccontains 'New chat') { throw 'The sidebar remained visible.' }
    $null = Invoke-Desktop toggle (Find-Control $tree 'Show sidebar' 'Toggle')
    $tree = Wait-WindowTree 'Hide sidebar'
    $null = Invoke-Desktop click (Find-Control $tree 'New chat' 'Click')
    $null = Wait-WindowTree 'Start a chat'
    Assert-Value ''
    $editor = Find-Control (Get-WindowTree) 'Message' 'SetValue'
    $null = Invoke-Desktop set-value $editor $fixture
    Assert-Value $fixture
    $null = Invoke-Desktop click (Find-Control (Get-WindowTree) 'Send' 'Click')
    $null = Wait-WindowTree 'Stop'
    Assert-Value ''
    $stop = Find-Control (Get-WindowTree) 'Stop' 'Click'
    $null = Invoke-Desktop click $stop
    $tree = Wait-WindowTree 'Stopped'
    $null = Find-Control $tree 'Send' 'Click'
    Write-Output 'Agent Desktop passed: hide/show sidebar, new chat, edit/read draft, Send, Stop, and Send restored.'
} finally {
    try {
        $null = & agent-desktop close-app --app $launch.window.app_name --window-id $windowId --session $session
    } finally {
        # This instance was started with --no-attach and uses only a simulated draft.
        $preview = Get-Process -Id $launch.pid -ErrorAction SilentlyContinue
        if ($preview -and $preview.Path -eq $binary -and !$preview.WaitForExit(1000)) {
            Stop-Process -Id $preview.Id
        }
    }
}
