# Выпуск версии из Cargo.toml: тесты, сборка, тег и релиз GitHub, который найдут обновления.
# Пример: powershell -ExecutionPolicy Bypass -File tools\release.ps1 -Notes docs\releases\0.2.0.md
param([Parameter(Mandatory)][string]$Notes)
$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot\.."
$Notes = (Resolve-Path $Notes).Path
$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
if (git status --porcelain) { throw 'Есть несохранённые изменения, сначала сделайте коммит.' }
if ($env:STICKMORPH_VERSION -or $env:STICKMORPH_BREAK -or $env:STICKMORPH_RELEASE) { throw 'Заданы переменные проверочной сборки STICKMORPH_*.' }
$ErrorActionPreference = 'Continue'   # cargo и git пишут ход работы в stderr
cargo test --lib; if ($LASTEXITCODE) { throw 'Тесты не прошли.' }
cargo build --release; if ($LASTEXITCODE) { throw 'Сборка не удалась.' }
git push; if ($LASTEXITCODE) { throw 'Не удалось отправить код.' }
# Версии до 0.9.0 ищут файл под прежним именем: без него они не увидят обновлений.
Copy-Item target\release\Stickmorph.exe target\release\GameProBridge.exe -Force
gh release create "v$version" target\release\Stickmorph.exe target\release\GameProBridge.exe --target (git rev-parse HEAD) --title "Stickmorph $version" --notes-file $Notes
if ($LASTEXITCODE) { throw 'Релиз не создан.' }
"Выпущена версия $version"
