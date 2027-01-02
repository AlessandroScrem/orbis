param(
    [Parameter(Mandatory)]
    [ValidateSet("linux", "windows")]
    [string]$Target
)

switch ($Target) {
    "linux" {
        $Command = 'cargo run --release'
    }
    "windows" {
        $Command = 'cargo run --target x86_64-pc-windows-gnu --release -- -v'
    }
}

Write-Host "Executing: wsl -d Ubuntu-26.04 -- bash -ic `"$Command`"" -ForegroundColor Cyan

wsl -d Ubuntu-26.04 -- bash -ic $Command