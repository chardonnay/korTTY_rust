# kortty shell integration for Windows PowerShell 5.1 and PowerShell 7.
# Dot-source this file after your existing profile configuration. Local automatic
# integration loads this in the new shell only and never changes a profile file.
if (-not (Get-Variable -Name __kortty_si_loaded -Scope Global -ValueOnly -ErrorAction SilentlyContinue) -and $env:TERM -ne 'dumb') {
    $global:__kortty_si_loaded = $true
    $global:__kortty_si_prompt = $function:prompt
    $global:__kortty_si_executing = $false
    $global:__kortty_si_read_line = if ($PSVersionTable.PSVersion.Major -ge 7 -and (Get-Module PSReadLine)) {
        $function:PSConsoleHostReadLine
    } else { $null }

    function global:__kortty_si_command_ready([string]$line) {
        if ([string]::IsNullOrWhiteSpace($line)) { return $false }
        $tokens = $null
        $parseErrors = $null
        $null = [System.Management.Automation.Language.Parser]::ParseInput($line, [ref]$tokens, [ref]$parseErrors)
        return $parseErrors.Count -eq 0
    }

    function global:__kortty_si_prompt_start {
        $escape = [char]27
        if ($PWD.Provider.Name -eq 'FileSystem') {
            $path = $PWD.ProviderPath
            if ($path.StartsWith('\\?\UNC\', [StringComparison]::OrdinalIgnoreCase)) {
                $path = '\\' + $path.Substring(8)
            } elseif ($path -match '^\\\\\?\\[A-Za-z]:\\') {
                $path = $path.Substring(4)
            }
            $uri = $null
            if ([Uri]::TryCreate($path, [UriKind]::Absolute, [ref]$uri) -and $uri.IsFile) {
                [Console]::Write("${escape}]7;$($uri.AbsoluteUri)`a")
            }
        }
        [Console]::Write("${escape}]133;A`a")
    }

    function global:prompt {
        $succeeded = $?
        $nativeExitVariable = Get-Variable -Name LASTEXITCODE -Scope Global -ErrorAction SilentlyContinue
        $nativeExit = if ($null -ne $nativeExitVariable) { $nativeExitVariable.Value } else { $null }
        $escape = [char]27
        if ($global:__kortty_si_executing) {
            $code = if ($succeeded) { 0 } else { 1 }
            [Console]::Write("${escape}]133;D;$code`a")
            $global:__kortty_si_executing = $false
        }
        if (-not $global:__kortty_si_read_line) { __kortty_si_prompt_start }
        if ($null -ne $nativeExitVariable) { $global:LASTEXITCODE = $nativeExit }
        $text = if ($global:__kortty_si_prompt) { & $global:__kortty_si_prompt } else { 'PS> ' }
        if ($null -ne $nativeExitVariable) { $global:LASTEXITCODE = $nativeExit }
        if ($global:__kortty_si_read_line) { return $text }
        return "$text${escape}]133;B`a"
    }

    # Emit the prompt and input marks after the Windows host has rendered the PowerShell 7 prompt.
    if ($global:__kortty_si_read_line) {
        function global:PSConsoleHostReadLine {
            __kortty_si_prompt_start
            [Console]::Write("$([char]27)]133;B`a")
            & $global:__kortty_si_read_line
        }
    }

    # Preserve custom Enter bindings. Without PSReadLine, only prompt boundaries
    # are emitted. kortty invalidates a prompt as soon as ordinary input arrives.
    if (Get-Module PSReadLine) {
        $enter = Get-PSReadLineKeyHandler -Bound | Where-Object { $_.Key -eq 'Enter' }
        if ($null -ne $enter -and $enter.Function -eq 'AcceptLine') {
            Set-PSReadLineKeyHandler -Key Enter -ScriptBlock {
                $line = ''
                $cursor = 0
                [Microsoft.PowerShell.PSConsoleReadLine]::GetBufferState([ref]$line, [ref]$cursor)
                if (__kortty_si_command_ready $line) {
                    [Console]::Write("$([char]27)]133;C`a")
                    $global:__kortty_si_executing = $true
                }
                [Microsoft.PowerShell.PSConsoleReadLine]::AcceptLine()
            }
        }
    }
}
