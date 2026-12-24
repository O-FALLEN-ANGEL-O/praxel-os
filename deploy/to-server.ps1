<#
Puts PraxelOS on your server, or updates it there. Run it again for a newer version: settings, apps and data stay.
  powershell -ExecutionPolicy Bypass -File deploy\to-server.ps1 -Server ubuntu@203.0.113.10 -Key C:\keys\oracle.key -Open
-Open shows it in your browser afterwards, through a private connection that ends with this window.
The user is ubuntu on Ubuntu servers and opc on Oracle Linux. Your key stays on this PC.
#>
param(
    [Parameter(Mandatory)][string]$Server,
    [string]$Key,
    [int]$SshPort = 22,
    # Where to open it on this PC, if something else already uses 7700.
    [int]$LocalPort = 7700,
    # Leave Docker alone. The App Store needs it.
    [switch]$NoDocker,
    [switch]$Open
)
$ErrorActionPreference = 'Stop'
function Quit($why) { Write-Host ''; Write-Host $why -ForegroundColor Red; exit 1 }
function Need($why) { if ($LASTEXITCODE) { Quit $why } }

if ($Server -notmatch '^[\w.-]+@[\w.:-]+$') { Quit 'Server should look like ubuntu@203.0.113.10' }
if ($Key -and -not (Test-Path -LiteralPath $Key -PathType Leaf)) { Quit "There is no key file at $Key" }
if (-not (Get-Command ssh -ErrorAction SilentlyContinue)) { Quit 'This PC has no SSH program. Add it in Windows Settings, Apps, Optional features, OpenSSH Client.' }
$address = $Server.Split('@')[1]
$dist = Join-Path (Split-Path $PSScriptRoot) 'dist'
# Only real errors: newer SSH programs also print advice that would look like a problem here.
$options = @('-o', 'LogLevel=ERROR', '-o', 'StrictHostKeyChecking=accept-new', '-o', 'ConnectTimeout=20', '-o', 'ServerAliveInterval=20')
# With a key, never fall back to asking for a password: Oracle's servers have none.
if ($Key) { $options += @('-i', $Key, '-o', 'IdentitiesOnly=yes', '-o', 'PasswordAuthentication=no', '-o', 'KbdInteractiveAuthentication=no') }

Write-Host "Asking $Server what kind of computer it is"
$arch = (& ssh @options -p $SshPort $Server 'uname -m' | Select-Object -Last 1)
Need @"
The server did not let this PC in. The line above says why:
- "Permission denied": the user or the key is not the right one. Oracle Linux servers use opc instead of ubuntu.
- "UNPROTECTED PRIVATE KEY FILE": other accounts of this PC can read the key. To fix that, run:
    icacls "$Key" /inheritance:r /grant:r "$($env:USERNAME):R"
- "invalid format": a .ppk file only works in PuTTY. Use the .key file from Oracle, or export it as OpenSSH in PuTTYgen.
- "Connection timed out": check the address, and that port $SshPort is open in the VCN's security list.
- "HOST IDENTIFICATION HAS CHANGED": right if you made this server anew at the same address. Then run
    ssh-keygen -R $(if ($SshPort -eq 22) { $address } else { "`"[$address]:$SshPort`"" })
  and try again. If you did not, stop here: something else may be answering at that address.
"@
$arch = "$arch".Trim()
$program = Join-Path $dist "praxel-os-$arch"
if (-not (Test-Path -LiteralPath $program)) { Quit "There is no PraxelOS for a $arch server in $dist" }

Write-Host ('Sending PraxelOS for {0}, {1:n1} MB' -f $arch, ((Get-Item -LiteralPath $program).Length / 1MB))
& ssh @options -p $SshPort $Server 'rm -rf ~/praxel-kit && mkdir -m 700 ~/praxel-kit'
Need 'A folder for the files could not be made on the server.'
& scp @options -P $SshPort -q (Join-Path $dist 'install.sh') $program "${Server}:praxel-kit/"
Need 'The files did not arrive. Run this again.'

$flags = if ($NoDocker) { ' --no-docker' } else { '' }
# A screen for the installer, when there is one here: its questions and progress show as they come.
$screen = if ([Console]::IsInputRedirected) { '-T' } else { '-t' }
& ssh @options $screen -p $SshPort $Server "sudo bash ~/praxel-kit/install.sh --from-script$flags; code=`$?; rm -rf ~/praxel-kit; exit `$code"
Need 'The installer stopped. Its last lines above say why. After fixing that, run this again.'

$at = "$(& ssh @options -p $SshPort $Server "sudo sed -n 's/^PRAXEL_LISTEN=//p' /etc/praxel-os.env 2>/dev/null | tail -1")".Trim() -replace '^(0\.0\.0\.0)?:', 'localhost:'
if (-not $at) { $at = 'localhost:7700' }
if (-not $Open) {
    $with = if ($Key) { "-i `"$Key`" " } else { '' }; $port = if ($SshPort -ne 22) { "-p $SshPort " } else { '' }
    Write-Host "To open it: run the line below, leave that window open, and go to http://localhost:$LocalPort"
    Write-Host "  ssh $with$port-L ${LocalPort}:$at $Server" -ForegroundColor Yellow
    exit 0
}
if (Get-NetTCPConnection -LocalPort $LocalPort -State Listen -ErrorAction SilentlyContinue) { Quit "PraxelOS is installed. Something on this PC already uses port $LocalPort, so add -LocalPort 7701 and run this again to open it." }
Write-Host "Opening http://localhost:$LocalPort. Keep this window open while you use it. Ctrl+C ends the connection."
Start-Job { Start-Sleep 3; Start-Process "http://localhost:$using:LocalPort" } | Out-Null
& ssh @options -N -o ExitOnForwardFailure=yes -L "${LocalPort}:$at" -p $SshPort $Server
