# Publishes a draft release that release.yml built.
#   powershell -ExecutionPolicy Bypass -File publish-release.ps1 v0.3.0
# A version with a "-" (v0.4.0-beta.1) is published as a pre-release, which installed apps don't see.
# Anything else becomes GitHub's "latest" release, the feed installed apps read.
param([Parameter(Mandatory)][string]$Tag)
$ErrorActionPreference = 'Stop'
$repo = 'bulutcan99/POECompanion'
$r = gh release view $Tag --repo $repo --json isDraft,assets | ConvertFrom-Json
if (-not $r.isDraft) { throw "$Tag is not a draft (already published?)" }
$names = $r.assets | ForEach-Object name
if ($names -notcontains 'latest.json') { throw "$Tag has no latest.json" }
if ($Tag.Contains('-')) { gh release edit $Tag --repo $repo --draft=false --prerelease }
else { gh release edit $Tag --repo $repo --draft=false --prerelease=false --latest }
if ($LASTEXITCODE -ne 0) { throw "publishing $Tag failed" }
Write-Host "Published $Tag"
