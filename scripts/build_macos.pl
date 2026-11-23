#!/usr/bin/env perl
use strict;
use warnings;
use FindBin;
use lib "$FindBin::Bin/lib";
use BuildToolchain;
use Cwd        qw(abs_path);
use File::Copy qw(copy);
use Digest::SHA;
my $root = abs_path("$FindBin::Bin/..");
chdir $root or die "$!";
my $formal = ( $ENV{OPENGODAI_BUILD_PROFILE} // 'development' ) eq 'formal';

if ($formal) {
    die
"Formal macOS signing requires OPENGODAI_MAC_SIGNING_IDENTITY and OPENGODAI_NOTARY_PROFILE\n"
      unless length( $ENV{OPENGODAI_MAC_SIGNING_IDENTITY} // '' )
      && length( $ENV{OPENGODAI_NOTARY_PROFILE} // '' );
}
BuildToolchain::pin($root);

# Distribution builds must not inherit host-specific instruction sets. Global
# flags take precedence over Cargo's per-target flags, so reject that ambiguity.
for my $name (
    qw(RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS)
  )
{
    die "Unset $name for the portable macOS ARM64 distribution build\n"
      if length( $ENV{$name} // '' );
}
$ENV{CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS} = '-C target-cpu=generic';
$ENV{MACOSX_DEPLOYMENT_TARGET}                    = '13.0';
sub run { system(@_) == 0 or die "Build command failed: @_\n"; }
run( $^X, 'scripts/check_brand.pl' );
run( $^X, 'scripts/build_ui.pl' );

# Verify upstream bytes before signing. Only the resulting approved digest is
# compiled into this formal build's privileged supervisor. Restore the cache.
my ( $core_backup, $backup_directory, $signed_core );

END {
    if ( defined($core_backup) && -f $core_backup ) {
        if ( copy( $core_backup, 'artifacts/core/xray' ) ) {
            unlink $core_backup;
            rmdir $backup_directory;
        }
        else {
            warn
"Restore official core cache failed; original retained at $core_backup\n";
        }
    }
    elsif ( defined $backup_directory ) { rmdir $backup_directory; }
}
if ($formal) {
    require File::Temp;
    $backup_directory = File::Temp::tempdir( CLEANUP => 0 );
    $core_backup      = "$backup_directory/xray";
    run( $^X, 'scripts/release/approved_core.pl',
        'verify', 'macos', 'aarch64', 'artifacts/core/xray' );
    copy( 'artifacts/core/xray', $core_backup )
      or die "Cannot preserve official core\n";
    run(
        '/usr/bin/codesign',                  '--force',
        '--options',                          'runtime',
        '--timestamp',                        '--sign',
        $ENV{OPENGODAI_MAC_SIGNING_IDENTITY}, 'artifacts/core/xray'
    );
    open my $core, '<', 'artifacts/core/xray' or die "$!";
    binmode $core;
    $signed_core = Digest::SHA->new(256)->addfile($core)->hexdigest;
    $ENV{OPENGODAI_SIGNED_CORE_SHA256} = $signed_core;
    $SIG{TERM} = sub { die "Formal build interrupted\n" };
    $SIG{INT}  = sub { die "Formal build interrupted\n" };
}

$ENV{DEVELOPER_DIR} //= '/Applications/Xcode.app/Contents/Developer';
run(
    "$ENV{HOME}/.cargo/bin/cargo-tauri", 'build',
    '--target',                          'aarch64-apple-darwin',
    '--bundles',                         'app',
    '--config',                          'src-tauri/tauri.macos.conf.json',
    '--',                                '--locked'
);
my $app =
"$root/target/aarch64-apple-darwin/release/bundle/macos/OpenGodAI FreeVPN.app";
if ($formal) {
    my $identity = $ENV{OPENGODAI_MAC_SIGNING_IDENTITY};
    open my $core, '<', "$app/Contents/Resources/xray/xray" or die "$!";
    binmode $core;
    die "Bundled signed core differs from approved digest\n"
      unless Digest::SHA->new(256)->addfile($core)->hexdigest eq $signed_core;

# The known signed core is pinned; no unsigned historical archive is executable content.
    unlink "$app/Contents/Resources/xray/release.zip"
      if -f "$app/Contents/Resources/xray/release.zip";
    run( '/usr/bin/codesign', '--force', '--options', 'runtime', '--timestamp',
        '--sign', $identity, $app );
    require File::Temp;
    my $directory = File::Temp::tempdir( CLEANUP => 1 );
    my $archive   = "$directory/application.zip";
    run( '/usr/bin/ditto', '-c', '-k', '--keepParent', $app, $archive );
    run( '/usr/bin/xcrun', 'notarytool', 'submit', $archive,
        '--keychain-profile', $ENV{OPENGODAI_NOTARY_PROFILE}, '--wait' );
    run( '/usr/bin/xcrun', 'stapler', 'staple', $app );
    run( '/usr/sbin/spctl', '--assess', '--type', 'execute', '--verbose',
        $app );
}
else {
    run( '/usr/bin/codesign', '--force', '--sign', '-', '--timestamp=none',
        $app );
}
run( '/usr/bin/codesign', '--verify', '--deep', '--strict', $app );
run( $^X, 'scripts/check_macos_arm64.pl', $app );
print "macOS ARM64 app: $app\n";
