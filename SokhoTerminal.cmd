@echo off
setlocal
where wt.exe >nul 2>&1
if %errorlevel%==0 (
    start "" wt.exe -p "Sokho Shell"
) else (
    call "%~dp0sokho.cmd" %*
)
endlocal
