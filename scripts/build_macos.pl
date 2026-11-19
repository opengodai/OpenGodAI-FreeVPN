#!/usr/bin/env perl
use strict;
use warnings;
use FindBin;
use lib "$FindBin::Bin/lib";
use BuildToolchain;
use Cwd qw(abs_path);
my $root=abs_path("$FindBin::Bin/..");chdir $root or die "$!";
BuildToolchain::pin($root);
sub run {system(@_)==0 or die "Build command failed: @_\n";}
run($^X,'scripts/build_brand.pl');
run($^X,'scripts/build_ui.pl');

$ENV{DEVELOPER_DIR}//='/Applications/Xcode.app/Contents/Developer';
$ENV{CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS}//='-C target-cpu=apple-m5';
run("$ENV{HOME}/.cargo/bin/cargo-tauri",'build','--target','aarch64-apple-darwin','--bundles','app','--config','src-tauri/tauri.macos.conf.json','--','--locked');
my $app="$root/target/aarch64-apple-darwin/release/bundle/macos/OpenGodAI FreeVPN.app";
run('/usr/bin/codesign','--force','--sign','-','--timestamp=none',$app);
run('/usr/bin/codesign','--verify','--deep','--strict',$app);
print "M5 Max app: $app\n";
