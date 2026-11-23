#!/usr/bin/env perl
use strict;
use warnings;
use FindBin;
use Cwd         qw(abs_path);
use File::Path  qw(remove_tree);
use Time::HiRes qw(sleep);
my $root = abs_path("$FindBin::Bin/..");
my $source =
"$root/target/aarch64-apple-darwin/release/bundle/macos/OpenGodAI FreeVPN.app";
my $target   = '/Applications/OpenGodAI FreeVPN.app';
my $legacy   = '/Applications/AI Free VPN.app';
my $stage    = "/Applications/.OpenGodAI-FreeVPN-install-$$.app";
my $previous = "/Applications/.OpenGodAI-FreeVPN-previous-$$.app";
sub run { system(@_) == 0 or die "Installation operation failed: $_[0]\n"; }

sub identity {
    my ($path) = @_;
    open my $f, '-|', '/usr/libexec/PlistBuddy', '-c',
      'Print :CFBundleIdentifier', "$path/Contents/Info.plist"
      or die $!;
    my $id = <$f> // '';
    close $f;
    chomp $id;
    return $id;
}
die "Build the application first\n" unless -d $source;
die "Unexpected application identity\n"
  unless identity($source) eq 'ai.opengod.freevpn';
for my $existing ( $target, $legacy ) {
    die "Unsafe existing application path\n"
      if -l $existing
      || ( -e $existing && identity($existing) ne 'ai.opengod.freevpn' );
}
die "Both application names exist; preserve the legacy copy before updating\n"
  if -e $target && -e $legacy;
my $existing = -d $target ? $target : $legacy;
die "Installation staging path already exists\n" if -e $stage || -e $previous;
run( '/usr/bin/codesign', '--verify', $source );
run( '/usr/bin/osascript', '-e',
        'if application "'
      . $existing
      . '" is running then tell application "'
      . $existing
      . '" to quit' )
  if -d $existing;
for ( 1 .. 100 ) {
    last if system( '/usr/bin/pgrep', '-x', 'ai-free-vpn' ) != 0;
    sleep .1;
}
die "Application is still shutting down\n"
  if system( '/usr/bin/pgrep', '-x', 'ai-free-vpn' ) == 0;
run( '/usr/bin/ditto',    $source,    $stage );
run( '/usr/bin/codesign', '--verify', $stage );
my $had_previous = -d $existing;
rename( $existing, $previous )
  or die "Cannot stage the previous application: $!\n"
  if $had_previous;
if ( !rename( $stage, $target ) ) {
    rename( $previous, $existing ) if $had_previous;
    die "Cannot activate application: $!\n";
}
if ( system( '/usr/bin/codesign', '--verify', $target ) != 0 ) {
    rename( $target,   $stage );
    rename( $previous, $existing ) if $had_previous;
    die "Installed signature verification failed\n";
}
run( '/usr/bin/perl', "$FindBin::Bin/install_macos_helper.pl" );
run( '/usr/bin/open', '-a', $target );
remove_tree($previous) if $had_previous;
print "Installed and opened: $target\n";
