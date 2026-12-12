@echo off
setlocal
title LexyFolio: ondertekeningssleutel aanmaken
cd /d "%~dp0.."
set "KEYDIR=%USERPROFILE%\.lexyfolio-signing"
set "KEY=%KEYDIR%\lexyfolio.key"

echo.
echo ============================================================
echo   LexyFolio: sleutel voor automatische updates aanmaken
echo ============================================================
echo.
echo Deze sleutel bewijst dat updates echt van jou komen.
echo De GEHEIME sleutel blijft op deze pc (en straks in je GitHub Secrets).
echo Hij komt NOOIT in de repository.
echo.

where npx >nul 2>nul
if errorlevel 1 (
  echo Node.js is nog niet geinstalleerd. Dat is nodig voor deze stap.
  echo De downloadpagina wordt nu geopend: kies de LTS-versie, installeer met de standaardopties,
  echo sluit dit venster en start dit script daarna opnieuw.
  start "" https://nodejs.org/en/download
  pause
  exit /b 1
)

if exist "%KEY%" (
  echo Er bestaat al een sleutel in %KEYDIR%.
  echo LET OP: vervang hem alleen als er nog GEEN release met deze sleutel is uitgebracht,
  echo of als je het wachtwoord kwijt bent. Anders krijgen bestaande gebruikers geen updates meer.
  echo.
  choice /c JN /m "Oude sleutel verwijderen en een nieuwe maken"
  if errorlevel 2 exit /b 1
  del /q "%KEY%" "%KEY%.pub" 2>nul
  echo Oude sleutel verwijderd.
  echo.
)

mkdir "%KEYDIR%" 2>nul
echo STAP 1 van 4: kies een STERK wachtwoord voor de sleutel (je ziet niets verschijnen terwijl je typt).
echo            Schrijf het meteen in je wachtwoordmanager.
echo.
call npx --yes @tauri-apps/cli@2 signer generate -w "%KEY%"
if errorlevel 1 goto :fout
if not exist "%KEY%.pub" goto :fout

rem De publieke sleutel is niet geheim: Claude zet hem in tauri.conf.json.
copy /y "%KEY%.pub" "updater-pubkey.txt" >nul

echo.
echo ============================================================
echo STAP 2 van 4: de geheime sleutel staat nu op je klembord.
echo ============================================================
type "%KEY%" | clip
echo Je browser opent GitHub. Vul in:
echo     Name:    TAURI_SIGNING_PRIVATE_KEY
echo     Secret:  plakken met Ctrl+V
echo en klik op "Add secret".
echo Bestaat dit secret al? Ga dan naar Settings, Secrets and variables, Actions,
echo klik op het potlood naast TAURI_SIGNING_PRIVATE_KEY, plak en klik op "Update secret".
start "" https://github.com/ViktorVD/LexyFolio/settings/secrets/actions/new
echo.
pause

echo.
echo ============================================================
echo STAP 3 van 4: maak nog een secret aan.
echo ============================================================
echo     Name:    TAURI_SIGNING_PRIVATE_KEY_PASSWORD
echo     Secret:  het wachtwoord dat je in stap 1 koos
echo (Bestaat het al? Gebruik dan het potlood en "Update secret".)
start "" https://github.com/ViktorVD/LexyFolio/settings/secrets/actions/new
echo.
pause
echo. | clip

echo.
echo ============================================================
echo STAP 4 van 4: reservekopie
echo ============================================================
echo De map met je sleutel wordt nu geopend:
echo     %KEYDIR%
echo Bewaar het bestand lexyfolio.key in je wachtwoordmanager EN op een USB-stick.
echo Daarna mag je het van deze pc verwijderen.
start "" "%KEYDIR%"
echo.
echo Klaar! Laat Claude weten dat de sleutel is aangemaakt.
pause
exit /b 0

:fout
echo.
echo *** Er ging iets mis. Maak een screenshot van dit venster en stuur het door. ***
pause
exit /b 1
