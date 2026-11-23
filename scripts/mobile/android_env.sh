# Respect the configured SDK and JDK on CI and use their installed paths on macOS.
export ANDROID_HOME=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
android_homebrew_jdk=/opt/homebrew/opt/openjdk/libexec/openjdk.jdk/Contents/Home
if [ -z "${JAVA_HOME:-}" ] && [ -x "$android_homebrew_jdk/bin/java" ]; then
  export JAVA_HOME="$android_homebrew_jdk"
fi
if [ -n "${JAVA_HOME:-}" ]; then
  export PATH="$JAVA_HOME/bin:$PATH"
fi
