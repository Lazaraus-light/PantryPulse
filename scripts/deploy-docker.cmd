@echo off
setlocal
powershell -ExecutionPolicy Bypass -File "%~dp0deploy-docker.ps1" %*
