#!/usr/bin/env perl
use strict;
use warnings;
use FindBin;
use lib "$FindBin::Bin/lib";
use BuildToolchain;
use Cwd qw(abs_path);
my $root=abs_path("$FindBin::Bin/..");chdir $root or die "$!";
BuildToolchain::pin($root);
# Distribution builds must not inherit host-specific instruction sets. Global
# flags take precedence over Cargo's per-target flags, so reject that ambiguity.
for my $name (qw(RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS)) {
  die "Unset $name for the portable macOS ARM64 distribution build\n" if length($ENV{$name}//'');
}
$ENV{CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS}='-C target-cpu=generic';
$ENV{MACOSX_DEPLOYMENT_TARGET}='13.0';
sub run {system(@_)==0 or die "Build command failed: @_\n";}
run($^X,'scripts/check_brand.pl');
run($^X,'scripts/build_ui.pl');

$ENV{DEVELOPER_DIR}//='/Applications/Xcode.app/Contents/Developer';
run("$ENV{HOME}/.cargo/bin/cargo-tauri",'build','--target','aarch64-apple-darwin','--bundles','app','--config','src-tauri/tauri.macos.conf.json','--','--locked');
my $app="$root/target/aarch64-apple-darwin/release/bundle/macos/OpenGodAI FreeVPN.app";
run('/usr/bin/codesign','--force','--sign','-','--timestamp=none',$app);
run('/usr/bin/codesign','--verify','--deep','--strict',$app);
run($^X,'scripts/check_macos_arm64.pl',$app);
print "macOS ARM64 app: $app\n";
