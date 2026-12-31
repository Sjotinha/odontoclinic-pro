@echo off
rem Executa o Tauri CLI dentro de apps\desktop com o ambiente de build do Windows.
rem Uso: scripts\tauri.cmd <argumentos do tauri>   (ex.: build --debug --no-bundle)
setlocal
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul 2>&1
set "PATH=%USERPROFILE%\.cargo\bin;C:\Strawberry\c\bin;C:\Strawberry\perl\bin;%PATH%"
cd /d "%~dp0..\apps\desktop"
call npx tauri %*
exit /b %ERRORLEVEL%
