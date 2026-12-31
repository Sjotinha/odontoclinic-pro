@echo off
rem Executa o cargo com o ambiente de build do Windows (MSVC + Strawberry Perl/NASM + Rust).
rem Uso: scripts\cargo.cmd <argumentos do cargo>
setlocal
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul 2>&1
set "PATH=%USERPROFILE%\.cargo\bin;C:\Strawberry\c\bin;C:\Strawberry\perl\bin;%PATH%"
cargo %*
exit /b %ERRORLEVEL%
