@echo off
if exist "%~dp0sokho.exe" (
    "%~dp0sokho.exe" %*
) else (
    "%~dp0target\release\sokho.exe" %*
)
