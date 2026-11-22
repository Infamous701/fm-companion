# Shared PreToolUse hook for Antigravity (.agents/hooks.json) and Claude Code (.claude/settings.json).
# Blocks direct manual edits to app/src/bindings.ts (auto-generated from Rust via ts-rs).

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
$path = ""

if ($isAntigravity) {
    if ($null -ne $payload.toolCall.args -and $null -ne $payload.toolCall.args.Path) {
        $path = [string]$payload.toolCall.args.Path
    }
} elseif ($null -ne $payload.tool_input -and $null -ne $payload.tool_input.file_path) {
    $path = [string]$payload.tool_input.file_path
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
            $obj = @{
                hookSpecificOutput = @{
                    hookEventName = "PreToolUse"
                    permissionDecision = $Decision
                    permissionDecisionReason = $Reason
                }
            }
            Write-Output ($obj | ConvertTo-Json -Compress -Depth 4)
        }
    }
    exit 0
}

$normalized = $path -replace '\\', '/'
if ($normalized -match '(?i)(^|/)app/src/bindings\.ts$') {
    Emit-Decision -Decision "deny" -Reason "app/src/bindings.ts is generated from Rust (ts-rs) and must not be hand-edited. Update the Rust type in fm-store or fm-app and regenerate with: `$env:UPDATE_BINDINGS='1'; cargo test -p fm-app --test bindings"
}

Emit-Decision -Decision "allow" -Reason ""
