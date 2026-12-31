#!/bin/sh
set -eu
# Run from the repository root. Needs .NET 9 and the BepInEx/core folder of an installed or
# unpacked BepInExPack_Valheim. No Valheim files are referenced.
if [ -n "${MACHEIM_BEPINEX_CORE:-}" ]; then
  dotnet build tools/app-store-working-directory/WorkingDirectory.csproj -c Release "-p:BepInExCore=$MACHEIM_BEPINEX_CORE"
else
  dotnet build tools/app-store-working-directory/WorkingDirectory.csproj -c Release
fi
mkdir -p src-tauri/resources/app-store
cp tools/app-store-working-directory/bin/Release/net472/Macheim.WorkingDirectory.dll src-tauri/resources/app-store/
node scripts/verify-release.mjs --record-working-directory-build
