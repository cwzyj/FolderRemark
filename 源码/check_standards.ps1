param(
    [switch]$WithTests,
    [switch]$SkipClippy,
    [int]$ClippyBaseline = 0
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$src = Join-Path $PSScriptRoot 'src'
$failed = $false

function Fail([string]$msg) {
    Write-Host "[FAIL] $msg"
    $script:failed = $true
}

Write-Host '[check] 1/5 file line budget (<=300) ...'
# 旧快照恢复曾留下 ACL 不可读的空目录 `src\actions`（当前账户无删除权限）；跳过不可读目录，其余源码照常全量检查
$tooLong = @()
Get-ChildItem -LiteralPath $src -Recurse -Filter *.rs -ErrorAction SilentlyContinue | ForEach-Object {
    $n = [IO.File]::ReadAllLines($_.FullName).Count
    if ($n -gt 300) {
        $rel = $_.FullName.Substring($src.Length + 1)
        $tooLong += "${rel}: $n"
    }
}
if ($tooLong.Count -gt 0) {
    Fail ('files over 300 lines: ' + ($tooLong -join ', '))
} else {
    Write-Host '[ok] all Rust files <= 300 lines'
}

Write-Host '[check] 2/5 production unwrap/expect ...'
$badUnwrap = @()
Get-ChildItem -LiteralPath $src -Recurse -Filter *.rs -ErrorAction SilentlyContinue | Where-Object {
    $_.FullName -notmatch '\\tests\\' -and
    $_.Name -ne 'tests.rs' -and
    $_.Name -notmatch '07_tests\.rs$'
} | ForEach-Object {
    $m = Select-String -LiteralPath $_.FullName -Pattern '\.unwrap\(\)|\.expect\('
    if ($m) {
        $rel = $_.FullName.Substring($src.Length + 1)
        foreach ($hit in $m) { $badUnwrap += "${rel}:$($hit.LineNumber)" }
    }
}
if ($badUnwrap.Count -gt 0) {
    Fail ('production unwrap/expect: ' + ($badUnwrap -join ', '))
} else {
    Write-Host '[ok] no unwrap/expect in production code'
}

Write-Host '[check] 3/5 settings registry access stays in config.rs ...'
$badCfg = @()
Get-ChildItem -LiteralPath $src -Recurse -Filter *.rs -ErrorAction SilentlyContinue | ForEach-Object {
    $rel = $_.FullName.Substring($src.Length + 1)
    if ($rel -in @('config.rs', 'consts\config.rs')) { return }
    $m = Select-String -LiteralPath $_.FullName -Pattern '\bSETTINGS_SUBKEY\b'
    if ($m) {
        foreach ($hit in $m) { $badCfg += "${rel}:$($hit.LineNumber)" }
    }
}
if ($badCfg.Count -gt 0) {
    Fail ('SETTINGS_SUBKEY used outside config: ' + ($badCfg -join ', '))
} else {
    Write-Host '[ok] settings key access is centralized'
}

Write-Host '[check] 4/5 deployment directory whitelist ...'
$appName = [string]::Concat([char]0x5E94, [char]0x7528)
$appDir = Join-Path $root $appName
$whitelist = @('Assets', 'ContextMenu', 'ContextMenu.msix', 'FolderRemark.exe', 'FolderRemarkContext.dll', 'install_context_menu.cmd', 'uninstall_context_menu.cmd')
if (Test-Path -LiteralPath $appDir) {
    $names = @(Get-ChildItem -LiteralPath $appDir -Force | ForEach-Object { $_.Name } | Sort-Object)
    $expected = @($whitelist | Sort-Object)
    if (($names -join '|') -ne ($expected -join '|')) {
        Fail ('app directory mismatch: ' + ($names -join ', '))
    } else {
        Write-Host '[ok] app directory has exactly the 7 whitelisted entries'
    }
} else {
    Write-Host '[skip] app directory not found'
}

Write-Host '[check] 5/5 rustc -D warnings metadata + optional defenses ...'
$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
if (Test-Path -LiteralPath $cargoBin) { $env:Path = $cargoBin + ';' + $env:Path }
$ErrorActionPreference = 'Continue'
$meta = Join-Path $env:TEMP 'fr_check_meta.rmeta'
$out = (& rustc --edition 2021 --emit=metadata -C opt-level=0 -D warnings (Join-Path $src 'main.rs') -o $meta 2>&1 | Out-String)
$rc = $LASTEXITCODE
if ($rc -ne 0) {
    Fail "rustc metadata failed`n$out"
} else {
    Write-Host '[ok] rustc metadata: 0 error 0 warning'
}
Remove-Item -LiteralPath $meta -Force -ErrorAction SilentlyContinue

if ($WithTests) {
    $testExe = Join-Path $env:TEMP 'fr_check_test.exe'
    $tout = (& rustc --edition 2021 --test -C linker=rust-lld -C target-feature=+crt-static -C opt-level=0 -D warnings (Join-Path $src 'main.rs') -o $testExe 2>&1 | Out-String)
    $trc = $LASTEXITCODE
    if ($trc -ne 0) {
        Fail "rustc test build failed`n$tout"
    } else {
        Write-Host '[ok] rustc test target builds with 0 warning'
    }
    Remove-Item -LiteralPath $testExe, ($testExe -replace '\.exe$', '.pdb') -Force -ErrorAction SilentlyContinue
}

if (-not $SkipClippy) {
    $clippy = Get-Command clippy-driver -ErrorAction SilentlyContinue
    if ($null -eq $clippy) {
        Write-Host '[skip] clippy-driver not found'
    } else {
        $clippyOut = Join-Path $env:TEMP 'fr_check_clippy.rmeta'
        $clog = (& clippy-driver --edition 2021 -C linker=rust-lld -C target-feature=+crt-static -C panic=abort --emit=metadata (Join-Path $src 'main.rs') -o $clippyOut -A clippy::not_unsafe_ptr_arg_deref 2>&1 | Out-String)
        $warn = ([regex]::Matches($clog, '(?m)^warning:')).Count
        $err = ([regex]::Matches($clog, '(?m)^error')).Count
        Remove-Item -LiteralPath $clippyOut -Force -ErrorAction SilentlyContinue
        if ($err -gt 0) {
            Fail "clippy errors: $err"
        } elseif ($warn -gt $ClippyBaseline) {
            Fail "clippy warnings regressed: $warn > baseline $ClippyBaseline"
        } else {
            Write-Host "[ok] clippy: 0 error, $warn warning(s) (baseline $ClippyBaseline)"
        }
    }
}

if ($failed) {
    Write-Host '[check] FAILED'
    exit 1
}
Write-Host '[check] PASSED'
exit 0