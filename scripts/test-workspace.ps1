# Runs the workspace test suite and prints one aggregate summary.
$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$lines = [System.Collections.Generic.List[string]]::new()

Push-Location $repoRoot
try {
    Write-Host "Running: cargo test --workspace"
    & cargo test --workspace 2>&1 | ForEach-Object {
        $line = "$_"
        $lines.Add($line)
        Write-Host $line
    }
    $cargoExitCode = $LASTEXITCODE
}
finally {
    Pop-Location
}

$summaryPattern = '^test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;'
$summaries = @(
    foreach ($line in $lines) {
        if ($line -match $summaryPattern) {
            [PSCustomObject]@{
                Passed  = [int]$Matches[1]
                Failed  = [int]$Matches[2]
                Ignored = [int]$Matches[3]
            }
        }
    }
)

if ($summaries.Count -eq 0) {
    Write-Warning "Cargo did not emit any test result summaries."
    exit $cargoExitCode
}

$passed = ($summaries | Measure-Object -Property Passed -Sum).Sum
$failed = ($summaries | Measure-Object -Property Failed -Sum).Sum
$ignored = ($summaries | Measure-Object -Property Ignored -Sum).Sum

Write-Host ""
Write-Host "Workspace test summary"
Write-Host "----------------------"
Write-Host ("Test suites: {0}" -f $summaries.Count)
Write-Host ("Passed:      {0}" -f $passed)
Write-Host ("Failed:      {0}" -f $failed)
Write-Host ("Ignored:     {0}" -f $ignored)

if ($cargoExitCode -ne 0) {
    Write-Host ("cargo test exited with code {0}." -f $cargoExitCode)
}

exit $cargoExitCode
