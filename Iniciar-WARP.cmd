@echo off
setlocal EnableExtensions DisableDelayedExpansion
set "runner=%~dp0victory-warp.exe"
set "VICTORY_WARP_RUNTIME=bundled"
set "VICTORY_D3D12_WARP=1"
if /i not "%~1"=="--system" goto options
set "runner=%~dp0victory.exe"
set "VICTORY_WARP_RUNTIME=system"
shift
:options
if not defined VICTORY_LOG set "VICTORY_LOG=info"
if not defined VICTORY_HOST_UPSCALE set "VICTORY_HOST_UPSCALE=0"
if not exist "%runner%" (
  echo Extraia o ZIP completo antes de iniciar.
  exit /b 2
)
if /i "%~1"=="--probe" goto probe
set "game=%~1"
if not defined game if defined VICTORY_GAME_EXE set "game=%VICTORY_GAME_EXE%"
if not defined game (
  echo Arraste seu executavel autorizado para Iniciar-WARP.bat, ou informe o caminho abaixo.
  set /p "game=Caminho do executavel: "
)
set "game=%game:"=%"
if not exist "%game%" (
  echo Executavel nao encontrado.
  exit /b 2
)
"%runner%" warp-info
if errorlevel 1 (
  echo A inicializacao falhou. Leia o erro acima. Para testar o WARP do Windows use --system --probe.
  exit /b 1
)
"%runner%" run "%game%" --console series-s --execute
exit /b %errorlevel%
:probe
"%runner%" warp-info
exit /b %errorlevel%
