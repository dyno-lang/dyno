# Gets the newest dyno for Windows.
#
#   irm https://raw.githubusercontent.com/dyno-lang/dyno/main/install.ps1 | iex
#
# The release goes to %LOCALAPPDATA%\dyno, with its examples and drivers, and
# that folder is put on your path. Run it again for a newer release: what an
# older one put there is replaced.
#
#   $env:DYNO_HOME      another place than %LOCALAPPDATA%\dyno
#   $env:DYNO_VERSION   a release such as v0.5.0, and not the newest

# In a block of its own, so that nothing here stays behind in your terminal.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

    $dir = if ($env:DYNO_HOME) { $env:DYNO_HOME } else { Join-Path $env:LOCALAPPDATA 'dyno' }
    $name = 'dyno-windows-x86_64'
    $from = 'https://github.com/dyno-lang/dyno/releases'
    $url = if ($env:DYNO_VERSION) { "$from/download/$env:DYNO_VERSION/$name.zip" } else { "$from/latest/download/$name.zip" }

    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('dyno-' + [guid]::NewGuid())
    New-Item -ItemType Directory $tmp | Out-Null
    try {
        try {
            Invoke-WebRequest $url -OutFile (Join-Path $tmp 'dyno.zip') -UseBasicParsing
        } catch {
            throw "Could not get $url"
        }
        Expand-Archive (Join-Path $tmp 'dyno.zip') -DestinationPath $tmp
        New-Item -ItemType Directory -Force $dir | Out-Null
        foreach ($f in Get-ChildItem (Join-Path $tmp $name)) {
            $old = Join-Path $dir $f.Name
            if (Test-Path $old) { Remove-Item -Recurse -Force $old }
            Move-Item $f.FullName $dir
        }
    } finally {
        Remove-Item -Recurse -Force $tmp
    }

    $dyno = Join-Path $dir 'dyno.exe'
    Write-Host "$(& $dyno -V) is in $dir."

    # For the terminals that are opened after this one, and for this one.
    $path = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (($path -split ';') -notcontains $dir) {
        [Environment]::SetEnvironmentVariable('Path', ("$path".TrimEnd(';') + ";$dir").TrimStart(';'), 'User')
        Write-Host "That folder is on your path now."
    }
    if (($env:Path -split ';') -notcontains $dir) { $env:Path = "$env:Path;$dir" }

    # dyno turns a program into C, so `dyno run` needs a C compiler.
    if (-not (Get-Command gcc -ErrorAction SilentlyContinue)) {
        Write-Host ""
        Write-Host "There is no C compiler here yet. dyno calls gcc: the one from MinGW-w64 will do."
    }

    Write-Host ""
    Write-Host "Try it:"
    Write-Host "  dyno run $(Join-Path $dir 'examples\arm.dy')"
}
