param([string]$Gradle="gradle", [string]$NdkVersion="27.2.12479018")
$ErrorActionPreference="Stop"
Push-Location (Resolve-Path "$PSScriptRoot\..")
try {
 if (!$env:ANDROID_HOME){$env:ANDROID_HOME="$env:LOCALAPPDATA\Android\Sdk"}
 if (!$env:JAVA_HOME){$env:JAVA_HOME="$env:ProgramFiles\Android\Android Studio\jbr"}
 $ndk="$env:ANDROID_HOME\ndk\$NdkVersion\toolchains\llvm\prebuilt\windows-x86_64\bin"
 $env:PATH="$ndk;$env:JAVA_HOME\bin;$env:PATH"
 $env:CC_aarch64_linux_android="$ndk\aarch64-linux-android28-clang.cmd"
 $env:AR_aarch64_linux_android="$ndk\llvm-ar.exe"
 $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$env:CC_aarch64_linux_android
 $libs="$PWD\android\app\src\main\jniLibs\arm64-v8a"
 New-Item -ItemType Directory -Force -Path $libs,dist | Out-Null
 cargo build --release --lib -p veyra --target aarch64-linux-android --locked
 if($LASTEXITCODE){throw "Android client build failed"}
 & "$ndk\llvm-strip.exe" --strip-unneeded target/aarch64-linux-android/release/libveyra_ui.so -o "$libs\libveyra_ui.so"
 if($LASTEXITCODE){throw "llvm-strip failed"}
 $env:GOOS="android"
 $env:GOARCH="arm64"
 $env:CGO_ENABLED="1"
 $env:CC=$env:CC_aarch64_linux_android
 go build -C vendor/amneziawg-go -buildmode=pie -trimpath -ldflags "-s -w -extldflags=-Wl,-z,max-page-size=16384" -o "$libs\libveyra_awg.so" ./cmd/veyra
 if($LASTEXITCODE){throw "AmneziaWG build failed"}
 & $Gradle -p android :app:assembleDebug :app:bundleDebug
 if($LASTEXITCODE){throw "Android packaging failed"}
 Copy-Item -LiteralPath 'android/app/build/outputs/apk/debug/app-debug.apk' -Destination 'dist/Veyra-android-arm64-debug.apk'
 Copy-Item -LiteralPath 'android/app/build/outputs/bundle/debug/app-debug.aab' -Destination 'dist/Veyra-android-arm64-debug.aab'
} finally {Pop-Location}
