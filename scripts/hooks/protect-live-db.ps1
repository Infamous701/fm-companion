# Shared PreToolUse hook for Antigravity (.agents/hooks.json) and Claude Code (.claude/settings.json).
# Prompts for confirmation before scanning directly into or deleting the live root fm-companion.db.

$ErrorActionPreference = "Stop"

$raw = [Console]::In.ReadToEnd()
if ([string]::IsNullOrWhiteSpace($raw)) {
    Write-Output '{"decision":"allow"}'
    exit 0
}

try {
    $payload = $raw | ConvertFrom-Json
} catch {
    Write-Output '{"decision":"allow"}'
    exit 0
}

$isAntigravity = $null -ne $payload.toolCall
$cmd = ""

if ($isAntigravity) {
    if ($null -ne $payload.toolCall.args -and $null -ne $payload.toolCall.args.CommandLine) {
        $cmd = [string]$payload.toolCall.args.CommandLine
    }
} elseif ($null -ne $payload.tool_input -and $null -ne $payload.tool_input.command) {
    $cmd = [string]$payload.tool_input.command
}

function Emit-Decision {
    param(
        [string]$Decision,
        [string]$Reason
    )
    if ($isAntigravity) {
        $obj = @{ decision = $Decision }
        if ($Reason) { $obj.reason = $Reason }
        Write-Output ($obj | ConvertTo-Json -Compress)
    } else {
        if ($Decision -eq "allow") {
            Write-Output '{}'
        } else {
            $claudeDecision = if ($Decision -eq "force_ask") { "ask" } else { $Decision }
            $obj = @{
                hookSpecificOutput = @{
                    hookEventName = "PreToolUse"
                    permissionDecision = $claudeDecision
                    permissionDecisionReason = $Reason
                }
            }
            Write-Output ($obj | ConvertTo-Json -Compress -Depth 4)
        }
    }
    exit 0
}

if ([string]::IsNullOrWhiteSpace($cmd)) {
    Emit-Decision -Decision "allow" -Reason ""
}

# 1. Guard against running `fm-cli scan` without `--db <copy>` (or explicitly targeting root fm-companion.db)
$isScan = $cmd -match '(?i)(fm-cli(\.exe)?|\b-p\s+fm-cli\b).*?\bscan\b'
if ($isScan) {
    $hasDbFlag = $cmd -match '(?i)--db(\s+|=)(?<target>\S+)'
    if (-not $hasDbFlag) {
        Emit-Decision -Decision "force_ask" -Reason "This command runs fm-cli scan directly against the live fm-companion.db. Pass --db <copy> for test scans, or confirm to scan the live database."
    }
    $target = $Matches['target'].Trim('"', "'")
    if ($target -match '(?i)^(\.[\\/])?fm-companion\.db$') {
        Emit-Decision -Decision "force_ask" -Reason "This command targets the live root fm-companion.db. Use a scratch copy path with --db <copy>, or confirm to proceed."
    }
}

# 2. Guard against deleting the live root fm-companion.db directly
$isDelete = $cmd -match '(?i)\b(rm|del|erase|Remove-Item)\b'
if ($isDelete -and ($cmd -match '(?i)(^|[\s"''`])(\.[\\/])?fm-companion\.db([\s"''`,;]|$)')) {
    Emit-Decision -Decision "force_ask" -Reason "This command deletes the live root fm-companion.db. Confirm to proceed."
}

Emit-Decision -Decision "allow" -Reason ""
