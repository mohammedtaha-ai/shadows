# Local RC installation drill. Never touches a personal profile or overwrites an existing installation.
[CmdletBinding()]
param(
  [Parameter(Mandatory)][ValidateSet('Install','Check','Uninstall')][string]$Action,
  [Parameter(Mandatory)][string]$Archive,
  [Parameter(Mandatory)][ValidatePattern('^[0-9A-Fa-f]{64}$')][string]$Sha256,
  [Parameter(Mandatory)][string]$ParentDirectory
)
$ErrorActionPreference = 'Stop'
$root = Get-Item -LiteralPath $ParentDirectory
if (!$root.PSIsContainer -or $root.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) { throw 'Real directory required' }
$archiveFile = (Resolve-Path -LiteralPath $Archive).Path
if ((Get-FileHash -LiteralPath $archiveFile -Algorithm SHA256).Hash -ne $Sha256) { throw 'Wrong archive' }
$dest = [IO.Path]::GetFullPath([IO.Path]::Combine($root.FullName, 'Elon-Review-' + $Sha256.Substring(0,12)))
if ([IO.Path]::GetDirectoryName($dest) -ne $root.FullName.TrimEnd('\')) { throw 'Invalid staging location' }
$marker = Join-Path $dest '.elon-review'
$zip = [IO.Compression.ZipFile]::OpenRead($archiveFile)
try {
  $files = @{}
  foreach ($entry in $zip.Entries) {
    $parts = $entry.FullName.Split('/')
    if ($parts.Length -lt 2 -or $parts[0] -cne 'Elon' -or $entry.FullName -match '[:\\]|(^|/)\.{1,2}(/|$)|//|[ .](/|$)') { throw 'Unexpected path' }
    $name = [IO.Path]::GetFullPath([IO.Path]::Combine($dest, $entry.FullName))
    if (!$name.StartsWith($dest + '\Elon\', [StringComparison]::OrdinalIgnoreCase) -or $files.ContainsKey($name)) { throw 'Unsafe or duplicate path' }
    $files[$name] = $entry
  }
  if (!$files.ContainsKey((Join-Path $dest 'Elon\shadows-desktop.exe'))) { throw 'Missing executable' }
  if ($Action -eq 'Install') {
    if (Test-Path -LiteralPath $dest) { throw 'Destination exists' }
    New-Item -ItemType Directory -Path $dest | Out-Null
    [IO.Compression.ZipFile]::ExtractToDirectory($archiveFile, $dest)
    [IO.File]::WriteAllText($marker,$Sha256)
  }
  if ((Get-Item -LiteralPath $dest).Attributes.HasFlag([IO.FileAttributes]::ReparsePoint) -or [IO.File]::ReadAllText($marker) -ne $Sha256) { throw 'Missing installation receipt' }
  $remaining = $files.Count
  $directories = [Collections.Generic.List[string]]::new()
  $directories.Add($dest)
  for ($i=0; $i -lt $directories.Count; $i++) {
    foreach ($item in (Get-ChildItem -LiteralPath $directories[$i] -Force)) {
      if ($item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) { throw 'Link found' }
      if ($item.PSIsContainer) { $directories.Add($item.FullName); continue }
      if ($item.FullName -eq $marker) { continue }
      $expected = $files[$item.FullName]
      if ($null -eq $expected) { throw 'Additional file found. Keep installation.' }
      $stream = $expected.Open()
      try { $hash = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream)) }
      finally { $stream.Dispose() }
      if ((Get-FileHash -LiteralPath $item.FullName).Hash -ne $hash) { throw 'Changed file. Keep installation.' }
      $remaining--
    }
  }
  if ($remaining -ne 0) { throw 'Missing files' }
  if ($Action -eq 'Uninstall') {
    foreach ($file in $files.Keys) { Remove-Item -LiteralPath $file }
    Remove-Item -LiteralPath $marker
    for ($i=$directories.Count-1; $i -ge 0; $i--) { [IO.Directory]::Delete($directories[$i],$false) }
  }
  Write-Output "$Action OK $($files.Count) files"
} finally { $zip.Dispose() }
