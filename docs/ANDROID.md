# Calcy Android Packaging & Architecture Guide

Calcy Android (`crates/calcy-android`) delivers a touch-first scientific calculator powered by the exact same pure-Rust `calcy-core` mathematical engine as `calcy` (CLI) and `calcy-desktop`.

---

## Architecture Evaluation & Trade-Offs

- **GUI Framework**: [Slint](https://slint.rs/) (`1.19`) via `backend-android-activity-06` and `android.app.NativeActivity`.
- **Entry Point**: Rust `#[unsafe(no_mangle)] pub fn android_main(app: slint::android::AndroidApp)` in [`crates/calcy-android/src/lib.rs`](../crates/calcy-android/src/lib.rs) builds `libcalcy_android.so` as a `cdylib`.
- **Rendering**: Slint compiles [`crates/calcy-android/ui/mobile.slint`](../crates/calcy-android/ui/mobile.slint) at build time (`build.rs`) to native Rust widgets and renders with OpenGL ES (FemtoVG) or Slint's software fallback.
- **Limitations & Trade-Offs**:
  - `NativeActivity` keeps the binary 100% Kotlin/Java-free (`android:hasCode="false"`), eliminating JVM JNI glue for math evaluations.
  - Because `NativeActivity` skips standard Android XML `View` text fields, system soft-keyboard composition depends on Slint's `LineEdit` input-method bridge. Calcy Android therefore makes every digit, operator, constant, scientific function, and physical unit conversion accessible through large touch keycaps (`>= 48px`) and dedicated mobile tabs (`Calc`, `Units`, `History`, `Settings`).
  - Persistent history/settings on Android is designed around Android app-private storage (in-memory state works out of the box via `AndroidController`; integrating `AndroidApp::internal_data_path()` with `Settings::load_from_path` / `save_to_path` is straightforward once wiring platform-specific file pickers).

---

## Prerequisites

1. **Rust Toolchain & Android Targets**
   ```sh
   rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
   cargo install cargo-ndk
   ```

2. **Android SDK & NDK**
   - Android SDK `platform-35` (`compileSdk = 35`, `targetSdk = 35`, `minSdk = 26`, set `ANDROID_PLATFORM=android-35`)
   - Android NDK `27.0.12077973` (or update `ndkVersion` in `crates/calcy-android/android/app/build.gradle.kts`)
   - Java 17+ (`JAVA_HOME` set with `javac` on `PATH`, e.g. Android Studio's embedded `jbr`)
   - Set environment variables:
     - `ANDROID_HOME`
     - `ANDROID_SDK_ROOT`
     - `ANDROID_NDK_ROOT` (for example `$ANDROID_HOME/ndk/27.0.12077973`)
     - `ANDROID_PLATFORM=android-35`

---

## Building the Native Rust Library (`.so`)

From `crates/calcy-android/`:

```sh
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o android/app/src/main/jniLibs build --release
```

---

## Packaging an APK with Gradle

Once `libcalcy_android.so` has been placed into `crates/calcy-android/android/app/src/main/jniLibs/<abi>/`, build the APK from `crates/calcy-android/android/`:

```sh
gradle assembleDebug
# or with Gradle Wrapper if initialized locally:
./gradlew assembleDebug
```

Alternatively, `cargo apk` (`cargo-apk2`) can build directly from `crates/calcy-android`:

```sh
cargo apk2 build --release --target aarch64-linux-android --lib
```

The resulting APK embeds `libcalcy_android.so` for zero-C pure-Rust scientific evaluation on Android phones and tablets.
